//! Reading the config file: its TOML, every check of it and every error
//! it can have, into the settings the bot and its modules run from.

use russel_core::autoreply;
#[cfg(any(feature = "web", feature = "xmpp"))]
use russel_core::config::Secret;
use russel_core::config::{
    AutoreplyConfig, Config, LogPath, LogPaths, Persist, PersistOverride, Place, RlvPersist, Sit, Source, DEFAULT_LOGIN_URL,
    DEFAULT_REQUESTTP_TIMEOUT,
};
use russel_core::payments::{Interface, PaymentsConfig, MAX_AMOUNT};
use russel_core::perms::{Entry, Kind, Rule, Rules, CONFIG_KINDS};
use russel_core::startup::{self, Line};
use russel_protocol::login::hash_password;
#[cfg(feature = "web")]
use russel_web::WebConfig;
#[cfg(feature = "xmpp")]
use russel_xmpp::{XmppConfig, DEFAULT_XMPP_SERVER};
use serde::Deserialize;
use std::fmt;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

pub const DEFAULT_CONFIG_PATH: &str = "russelbot.toml";
const MAX_SCAN_DISTANCE: f64 = 1024.0;

/// What a config file gives: the bot's settings, and those of the
/// modules it has a table for.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub config: Config,
    /// The XMPP gateway, when the config has an `[xmpp]` table.
    #[cfg(feature = "xmpp")]
    pub xmpp: Option<XmppConfig>,
    /// The web interface, when the config has a `[web]` table.
    #[cfg(feature = "web")]
    pub web: Option<WebConfig>,
    /// A note for each deprecated key the config uses: that it is
    /// deprecated, and what to write instead.
    pub deprecated: Vec<String>,
}

impl Deref for Loaded {
    type Target = Config;

    fn deref(&self) -> &Config {
        &self.config
    }
}

#[derive(Debug, PartialEq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    login_url: Option<String>,
    user: Option<String>,
    password: Option<String>,
    password_hash: Option<String>,
    region: Option<String>,
    position: Option<Vec<f64>>,
    start: Option<String>,
    sit: Option<String>,
    object: Option<String>,
    // Kept untyped so that a wrong type is reported with the key's name.
    persist: Option<toml::Value>,
    log_chat: Option<toml::Value>,
    log_im: Option<toml::Value>,
    logs: Option<toml::Value>,
    fetch_offline_im: Option<toml::Value>,
    socket: Option<toml::Value>,
    requesttp_timeout: Option<toml::Value>,
    scan_distance: Option<toml::Value>,
    restore_attachments: Option<toml::Value>,
    rlv: Option<toml::Value>,
    perms: Option<toml::Value>,
    xmpp: Option<toml::Value>,
    web: Option<toml::Value>,
    autoreply: Option<toml::Value>,
    payments: Option<toml::Value>,
    startup: Option<toml::Value>,
    startup_file: Option<toml::Value>,
    sounds_dir: Option<toml::Value>,
}

fn is_password_hash(s: &str) -> bool {
    s.strip_prefix("$1$")
        .is_some_and(|hex| hex.len() == 32 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

fn err<T>(msg: impl Into<String>) -> Result<T, ConfigError> {
    Err(ConfigError(msg.into()))
}

fn required<T>(value: Option<T>, key: &str) -> Result<T, ConfigError> {
    value.ok_or_else(|| ConfigError(format!("`{key}` is required")))
}

fn flag(value: Option<toml::Value>, key: &str) -> Result<bool, ConfigError> {
    flag_or(value, key, false)
}

/// A boolean key that is `default` when left out.
fn flag_or(value: Option<toml::Value>, key: &str, default: bool) -> Result<bool, ConfigError> {
    match value {
        None => Ok(default),
        Some(toml::Value::Boolean(on)) => Ok(on),
        Some(_) => err(format!("`{key}` must be true or false")),
    }
}

/// A TOML integer or float.
fn number(value: &toml::Value) -> Option<f64> {
    match value {
        toml::Value::Integer(n) => Some(*n as f64),
        toml::Value::Float(n) => Some(*n),
        _ => None,
    }
}

fn log_path(value: Option<toml::Value>, key: &'static str) -> Result<Option<LogPath>, ConfigError> {
    match value {
        None => Ok(None),
        Some(toml::Value::String(path)) if !path.is_empty() => Ok(Some(LogPath {
            path: PathBuf::from(path),
            key,
        })),
        Some(_) => err(format!("`{key}` must be a non-empty file path")),
    }
}

const LOGS_KEYS: &str = "`chat`, `im`, `group` and `transactions`";

/// The `[logs]` table and the deprecated `log_chat` and `log_im`, with the
/// note for each deprecated key the config has.
fn logs(
    table: Option<toml::Value>,
    log_chat: Option<toml::Value>,
    log_im: Option<toml::Value>,
    deprecated: &mut Vec<String>,
) -> Result<LogPaths, ConfigError> {
    let (mut chat, mut im, mut group, mut transactions) = (None, None, None, None);
    if let Some(value) = table {
        let toml::Value::Table(table) = value else {
            return err(format!("`logs` must be a table with the keys {LOGS_KEYS}"));
        };
        for (key, value) in table {
            match key.as_str() {
                "chat" => chat = log_path(Some(value), "logs.chat")?,
                "im" => im = log_path(Some(value), "logs.im")?,
                "group" => group = log_path(Some(value), "logs.group")?,
                "transactions" => transactions = log_path(Some(value), "logs.transactions")?,
                _ => return err(format!("`logs.{key}` is not a key of `logs`; its keys are {LOGS_KEYS}")),
            }
        }
    }
    let old_chat = log_path(log_chat, "log_chat")?;
    let old_im = log_path(log_im, "log_im")?;
    for (old, new, name) in [(&old_chat, &chat, "chat"), (&old_im, &im, "im")] {
        if old.is_some() && new.is_some() {
            return err(format!(
                "`log_{name}` and `logs.{name}` both name the {name} log; keep only `{name}` under `[logs]`"
            ));
        }
    }
    for (old, name) in [(&old_chat, "chat"), (&old_im, "im")] {
        if let Some(old) = old {
            deprecated.push(format!(
                "`log_{name}` is deprecated; write `{name} = {}` in the table `[logs]` instead \
                 (the table goes after the keys that are not in a table)",
                toml::Value::String(old.path.display().to_string())
            ));
        }
    }
    Ok(LogPaths {
        chat: chat.or(old_chat),
        im: im.or(old_im),
        group,
        transactions,
    })
}

const PAYMENTS_KEYS: &str = "`limit`, `perms`, `limit_renew`, `whitelist`, `blacklist` and `unlimited_list`";

/// One list of `[payments]`: avatars by login name and avatars and objects
/// by UUID, each once.
fn payment_list(key: &str, value: toml::Value) -> Result<Vec<Entry>, ConfigError> {
    let toml::Value::Array(values) = value else {
        return err(format!("`{key}` must be an array of avatar login names and UUIDs"));
    };
    let mut entries = Vec::new();
    for value in values {
        let Some(text) = value.as_str() else {
            return err(format!("`{key}` must hold avatar login names and UUIDs as strings"));
        };
        let entry = Entry::parse(text).map_err(|reason| ConfigError(format!("`{key}`: {reason}")))?;
        if !entries.contains(&entry) {
            entries.push(entry);
        }
    }
    Ok(entries)
}

/// The `[payments]` table.
fn payments(value: Option<toml::Value>) -> Result<Option<PaymentsConfig>, ConfigError> {
    const PERMS_FORM: &str = "an array of the interfaces that may pay: \"ctl\", \"xmpp\", \"web\" and \"handler\"";
    let Some(value) = value else {
        return Ok(None);
    };
    let toml::Value::Table(table) = value else {
        return err(format!("`payments` must be a table with the keys {PAYMENTS_KEYS}"));
    };
    let (mut limit, mut perms, mut renew) = (None, None, None);
    let (mut whitelist, mut blacklist, mut unlimited) = (None, Vec::new(), Vec::new());
    for (key, value) in table {
        match key.as_str() {
            "limit" => limit = Some(value),
            "perms" => perms = Some(value),
            "limit_renew" => renew = Some(value),
            "whitelist" => whitelist = Some(payment_list("payments.whitelist", value)?),
            "blacklist" => blacklist = payment_list("payments.blacklist", value)?,
            "unlimited_list" => unlimited = payment_list("payments.unlimited_list", value)?,
            _ => return err(format!("`payments.{key}` is not a key of `payments`; its keys are {PAYMENTS_KEYS}")),
        }
    }
    let limit = match required(limit, "payments.limit")? {
        toml::Value::String(word) if word == "unlimited" => None,
        toml::Value::Integer(n) if (0..=i64::from(MAX_AMOUNT)).contains(&n) => Some(n as u32),
        _ => {
            return err(format!(
                "`payments.limit` must be a whole number of L$ from 0 to {MAX_AMOUNT}, or \"unlimited\""
            ))
        }
    };
    let toml::Value::Array(names) = required(perms, "payments.perms")? else {
        return err(format!("`payments.perms` must be {PERMS_FORM}"));
    };
    let mut perms = [false; Interface::ALL.len()];
    for name in names {
        let Some(interface) = name.as_str().and_then(Interface::parse) else {
            return err(format!("`payments.perms` must be {PERMS_FORM}"));
        };
        perms[interface as usize] = true;
    }
    let renew = match renew {
        None => None,
        Some(toml::Value::String(text)) => {
            let duration = autoreply::parse_duration(&text).map_err(|why| ConfigError(format!("`payments.limit_renew`: {why}")))?;
            if duration.is_zero() {
                return err(format!(
                    "`payments.limit_renew` must be longer than zero: write {}",
                    autoreply::DURATION_FORM
                ));
            }
            Some(duration)
        }
        Some(_) => {
            return err(format!(
                "`payments.limit_renew` must be a string holding a duration: {}",
                autoreply::DURATION_FORM
            ))
        }
    };
    for (key, other) in [("whitelist", whitelist.as_deref().unwrap_or(&[])), ("unlimited_list", &unlimited)] {
        if let Some(both) = blacklist.iter().find(|entry| other.contains(entry)) {
            return err(format!(
                "`payments.blacklist` and `payments.{key}` both have the entry \"{both}\"; leave it out of one"
            ));
        }
    }
    Ok(Some(PaymentsConfig {
        limit,
        renew,
        perms,
        whitelist,
        blacklist,
        unlimited,
    }))
}

const PERSIST_FORMS: &str = "`persist` must be \"cur\", \"cfg\", \"off\" (or false), an array \
     [position, sit] of \"cur\" and \"cfg\", or a table with the keys `atstart`, `position`, `sit`, `rlv` and `override`";

fn source(value: &toml::Value) -> Option<Source> {
    match value.as_str() {
        Some("cur") => Some(Source::Cur),
        Some("cfg") => Some(Source::Cfg),
        _ => None,
    }
}

/// The config's `persist`: what the bot holds once the config placement is
/// reached, and the RLV persist setting and the persist override setting,
/// which only the table form can set.
fn persist(value: Option<toml::Value>) -> Result<(Persist, RlvPersist, PersistOverride), ConfigError> {
    let both = |source| Persist::On {
        position: source,
        sit: source,
    };
    let setting = match value {
        None => Persist::Off,
        Some(toml::Value::Boolean(false)) => Persist::Off,
        Some(toml::Value::String(word)) if word == "off" => Persist::Off,
        Some(word @ toml::Value::String(_)) => source(&word).map(both).ok_or(ConfigError(PERSIST_FORMS.to_string()))?,
        Some(toml::Value::Array(items)) => match &items[..] {
            [position, sit] => match (source(position), source(sit)) {
                (Some(position), Some(sit)) => Persist::On { position, sit },
                _ => return err(PERSIST_FORMS),
            },
            _ => return err(PERSIST_FORMS),
        },
        Some(toml::Value::Table(table)) => return persist_table(&table),
        Some(_) => return err(PERSIST_FORMS),
    };
    Ok((setting, RlvPersist::Drop, PersistOverride::default()))
}

/// The `override` key of the `persist` table: `"sit"`, `"tp"`, or an array
/// of these, each counting once.
fn persist_override(value: &toml::Value) -> Result<PersistOverride, ConfigError> {
    const FORMS: &str = "`persist.override` must be \"sit\", \"tp\" or an array of these";
    let words: Vec<&toml::Value> = match value {
        toml::Value::String(_) => vec![value],
        toml::Value::Array(items) => items.iter().collect(),
        _ => return err(FORMS),
    };
    let mut setting = PersistOverride::default();
    for word in words {
        match word.as_str() {
            Some("sit") => setting.sit = true,
            Some("tp") => setting.tp = true,
            _ => return err(FORMS),
        }
    }
    Ok(setting)
}

/// The entries of one array under `perms`, each of them once.
fn perms_entries(key: &str, values: &[toml::Value]) -> Result<Vec<Entry>, ConfigError> {
    let mut entries = Vec::new();
    for value in values {
        let Some(text) = value.as_str() else {
            return err(format!("`{key}` must hold avatar names and UUIDs as strings"));
        };
        if text.trim().eq_ignore_ascii_case("all") {
            let kind = key.rsplit('.').next().unwrap_or(key);
            return err(match key.starts_with("perms.autoaccept") {
                true => format!("`{key}` has \"all\" among its entries; write `{kind} = \"all\"`"),
                false => format!("`{key}` has the entry \"all\", which names nobody: exceptions are avatars and objects"),
            });
        }
        let entry = Entry::parse(text).map_err(|reason| ConfigError(format!("`{key}`: {reason}")))?;
        if !entries.contains(&entry) {
            entries.push(entry);
        }
    }
    Ok(entries)
}

/// The `perms` table: under `autoaccept` the rule of each kind of request,
/// under `except` its exceptions.
fn perms(value: Option<toml::Value>) -> Result<Rules, ConfigError> {
    let mut rules = Rules::default();
    let Some(value) = value else {
        return Ok(rules);
    };
    let toml::Value::Table(table) = value else {
        return err("`perms` must be a table with the tables `autoaccept` and `except`");
    };
    for (name, value) in &table {
        if name != "autoaccept" && name != "except" {
            return err(format!("`perms` has no key `{name}`; its keys are `autoaccept` and `except`"));
        }
        let toml::Value::Table(kinds) = value else {
            return err(format!(
                "`perms.{name}` must be a table whose keys are kinds of request: {CONFIG_KINDS}"
            ));
        };
        for (kind_name, value) in kinds {
            let key = format!("perms.{name}.{kind_name}");
            // The table is deprecated and takes the kinds it always took;
            // the newer ones are set with `perms` commands.
            let Some(kind) = Kind::parse_config(kind_name) else {
                return err(format!(
                    "`{key}` is no kind of request this table takes; its kinds are {CONFIG_KINDS}"
                ));
            };
            match (name.as_str(), value) {
                ("autoaccept", toml::Value::String(all)) if all == "all" => rules.set_rule(kind, Rule::All),
                ("autoaccept", toml::Value::Boolean(true)) => rules.set_rule(kind, Rule::All),
                ("autoaccept", toml::Value::Boolean(false)) => rules.set_rule(kind, Rule::List(Vec::new())),
                ("autoaccept", toml::Value::Array(values)) => rules.set_rule(kind, Rule::List(perms_entries(&key, values)?)),
                ("autoaccept", _) => {
                    return err(format!(
                        "`{key}` must be \"all\", true, false or an array of avatar names and UUIDs"
                    ))
                }
                (_, toml::Value::Array(values)) => rules.set_exceptions(kind, perms_entries(&key, values)?),
                _ => return err(format!("`{key}` must be an array of avatar names and UUIDs")),
            }
        }
    }
    for kind in Kind::ALL {
        let Rule::List(entries) = rules.rule(kind) else {
            continue;
        };
        if let Some(both) = entries.iter().find(|entry| rules.exceptions(kind).contains(entry)) {
            return err(format!(
                "`perms.autoaccept.{kind}` and `perms.except.{kind}` both have the entry \"{both}\"; leave it out of one"
            ));
        }
    }
    Ok(rules)
}

#[cfg(feature = "xmpp")]
const XMPP_KEYS: &str = "`component`, `server`, `secret` and `owners`";

#[cfg(feature = "xmpp")]
/// Whether `name` is a domain name: dot-separated labels of letters,
/// digits, `-` and `_`, none of them empty or starting or ending with `-`.
fn is_domain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 1023
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
}

#[cfg(feature = "xmpp")]
/// Whether `host` is this host: `localhost` or a loopback address, an
/// IPv6 one in brackets.
fn is_loopback(host: &str) -> bool {
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if let Some(v6) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return v6.parse::<std::net::Ipv6Addr>().is_ok_and(|ip| ip.is_loopback());
    }
    host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
}

/// The `[autoreply]` table.
fn autoreply(value: Option<toml::Value>) -> Result<Option<AutoreplyConfig>, ConfigError> {
    const KEYS: &str = "`message` and `pause`";
    let Some(value) = value else {
        return Ok(None);
    };
    let toml::Value::Table(table) = value else {
        return err(format!("`autoreply` must be a table with the keys {KEYS}"));
    };
    let (mut message, mut pause) = (None, None);
    for (key, value) in table {
        match key.as_str() {
            "message" => message = Some(value),
            "pause" => pause = Some(value),
            _ => return err(format!("`autoreply.{key}` is not a key of `autoreply`; its keys are {KEYS}")),
        }
    }
    let message = match required(message, "autoreply.message")? {
        toml::Value::String(text) => text,
        _ => return err("`autoreply.message` must be a string, the text sent back"),
    };
    autoreply::check_message(&message).map_err(|why| ConfigError(format!("`autoreply.message`: {why}")))?;
    let pause = match pause {
        None => autoreply::DEFAULT_PAUSE,
        Some(toml::Value::String(text)) => {
            autoreply::parse_duration(&text).map_err(|why| ConfigError(format!("`autoreply.pause`: {why}")))?
        }
        Some(_) => {
            return err(format!(
                "`autoreply.pause` must be a string holding a duration: {}",
                autoreply::DURATION_FORM
            ))
        }
    };
    Ok(Some(AutoreplyConfig { message, pause }))
}

#[cfg(feature = "xmpp")]
/// The `[xmpp]` table.
fn xmpp(value: Option<toml::Value>) -> Result<Option<XmppConfig>, ConfigError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let toml::Value::Table(table) = value else {
        return err(format!("`xmpp` must be a table with the keys {XMPP_KEYS}"));
    };
    let (mut component, mut server, mut secret, mut owners) = (None, None, None, None);
    for (key, value) in table {
        match key.as_str() {
            "component" => component = Some(value),
            "server" => server = Some(value),
            "secret" => secret = Some(value),
            "owners" => owners = Some(value),
            _ => return err(format!("`xmpp.{key}` is not a key of `xmpp`; its keys are {XMPP_KEYS}")),
        }
    }

    let component = match required(component, "xmpp.component")? {
        toml::Value::String(name) => name.trim().to_lowercase(),
        _ => return err("`xmpp.component` must be a domain name, such as \"russel.sl.example.org\""),
    };
    if component.contains('@') || component.contains('/') {
        return err(format!(
            "`xmpp.component` is \"{component}\", which is an account or an address with a resource; \
             it must be a domain name of its own, such as \"russel.sl.example.org\""
        ));
    }
    if !is_domain(&component) {
        return err(format!("`xmpp.component` is \"{component}\", which is not a domain name"));
    }

    let server = match server {
        None => DEFAULT_XMPP_SERVER.to_string(),
        Some(toml::Value::String(address)) => address.trim().to_string(),
        Some(_) => return err("`xmpp.server` must be a string `host:port`, such as \"127.0.0.1:5347\""),
    };
    let Some((host, port)) = server.rsplit_once(':') else {
        return err(format!(
            "`xmpp.server` is \"{server}\"; it must be `host:port`, such as \"127.0.0.1:5347\""
        ));
    };
    if !port.parse::<u16>().is_ok_and(|port| port > 0) {
        return err(format!(
            "`xmpp.server` has the port \"{port}\"; it must be a number from 1 to 65535"
        ));
    }
    if !is_loopback(host) {
        return err(format!(
            "`xmpp.server` is on \"{host}\": the component connection is not encrypted and must stay \
             on this host, so the host must be `localhost` or a loopback address such as 127.0.0.1"
        ));
    }

    let secret = match required(secret, "xmpp.secret")? {
        toml::Value::String(secret) if !secret.is_empty() => Secret::new(secret),
        _ => return err("`xmpp.secret` must be a non-empty string"),
    };

    const OWNERS: &str = "`xmpp.owners` must be a non-empty array of bare XMPP addresses `user@domain`";
    let toml::Value::Array(entries) = required(owners, "xmpp.owners")? else {
        return err(OWNERS);
    };
    if entries.is_empty() {
        return err(OWNERS);
    }
    let mut list: Vec<String> = Vec::new();
    for entry in entries {
        let Some(text) = entry.as_str() else {
            return err(OWNERS);
        };
        let address = text.trim().to_lowercase();
        let bare = match address.split_once('@') {
            Some((user, domain)) => !user.is_empty() && !user.contains(['/', '"', '&', '\'', '<', '>', ':', ' ']) && is_domain(domain),
            None => false,
        };
        if !bare {
            return err(format!(
                "`xmpp.owners` has the entry \"{text}\", which is not a bare address; write `user@domain`, without a resource"
            ));
        }
        if !list.contains(&address) {
            list.push(address);
        }
    }

    Ok(Some(XmppConfig {
        component,
        server,
        secret,
        owners: list,
    }))
}

#[cfg(feature = "web")]
const WEB_KEYS: &str = "`listen` and `password`";

#[cfg(feature = "web")]
/// The `[web]` table.
fn web(value: Option<toml::Value>) -> Result<Option<WebConfig>, ConfigError> {
    const FORM: &str = "it must be `host:port`, such as \"127.0.0.1:8080\"";
    let Some(value) = value else {
        return Ok(None);
    };
    let toml::Value::Table(table) = value else {
        return err(format!("`web` must be a table with the keys {WEB_KEYS}"));
    };
    let (mut listen, mut password) = (None, None);
    for (key, value) in table {
        match key.as_str() {
            "listen" => listen = Some(value),
            "password" => password = Some(value),
            _ => return err(format!("`web.{key}` is not a key of `web`; its keys are {WEB_KEYS}")),
        }
    }

    let listen = match required(listen, "web.listen")? {
        toml::Value::String(address) => address.trim().to_string(),
        _ => return err(format!("`web.listen` must be a string; {FORM}")),
    };
    let Some((host, port)) = listen.rsplit_once(':') else {
        return err(format!("`web.listen` is \"{listen}\"; {FORM}"));
    };
    let Some(port) = port.parse::<u16>().ok().filter(|port| *port > 0) else {
        return err(format!("`web.listen` is \"{listen}\"; {FORM}, with a port from 1 to 65535"));
    };
    let ip: Option<std::net::IpAddr> = if host.eq_ignore_ascii_case("localhost") {
        Some(std::net::Ipv4Addr::LOCALHOST.into())
    } else if let Some(v6) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        v6.parse::<std::net::Ipv6Addr>().ok().map(Into::into)
    } else {
        host.parse::<std::net::Ipv4Addr>().ok().map(Into::into)
    };
    let Some(ip) = ip else {
        return err(format!(
            "`web.listen` is on \"{host}\"; {FORM}: the host must be `localhost` or an IP address, \
             an IPv6 address in square brackets"
        ));
    };

    let password = match password {
        None => None,
        Some(toml::Value::String(password)) if !password.is_empty() => Some(Secret::new(password)),
        Some(_) => return err("`web.password` must be a non-empty string"),
    };

    // The sounds it serves are `sounds_dir`'s, which the program hands it.
    Ok(Some(WebConfig {
        listen: std::net::SocketAddr::new(ip, port),
        password,
        sounds: None,
    }))
}

/// The table form of `persist`. `atstart` says whether anything is held
/// once the config placement is reached; `position` and `sit` imply it.
fn persist_table(table: &toml::Table) -> Result<(Persist, RlvPersist, PersistOverride), ConfigError> {
    let (mut position, mut sit, mut atstart, mut rlv) = (None, None, None, RlvPersist::Drop);
    let mut overridden = PersistOverride::default();
    for (key, value) in table {
        match key.as_str() {
            "position" | "sit" => {
                let source = source(value).ok_or_else(|| ConfigError(format!("`persist.{key}` must be \"cur\" or \"cfg\"")))?;
                *(if key == "position" { &mut position } else { &mut sit }) = Some(source);
            }
            "atstart" => match value {
                toml::Value::Boolean(on) => atstart = Some(*on),
                _ => return err("`persist.atstart` must be true or false"),
            },
            "rlv" => {
                rlv = match value.as_str() {
                    Some("drop") => RlvPersist::Drop,
                    Some("follow") => RlvPersist::Follow,
                    _ => return err("`persist.rlv` must be \"drop\" or \"follow\""),
                }
            }
            "override" => overridden = persist_override(value)?,
            _ => {
                return err(format!(
                    "`persist` has no key `{key}`; its keys are `atstart`, `position`, `sit`, `rlv` and `override`"
                ))
            }
        }
    }
    let valued = [("position", position), ("sit", sit)]
        .into_iter()
        .find(|(_, value)| value.is_some());
    let on = match (atstart, valued) {
        (Some(false), Some((key, _))) => {
            return err(format!(
                "`persist.atstart` is false, but `persist.{key}` says what to hold; leave one of them out"
            ))
        }
        (Some(on), _) => on,
        (None, valued) => valued.is_some(),
    };
    let setting = match on {
        true => Persist::On {
            position: position.unwrap_or(Source::Cur),
            sit: sit.unwrap_or(Source::Cur),
        },
        false => Persist::Off,
    };
    Ok((setting, rlv, overridden))
}

/// The startup script under `key`, read into its commands.
fn script(key: &str, text: &str) -> Result<Vec<Line>, ConfigError> {
    startup::parse(text).map_err(|e| ConfigError(format!("`{key}`: line {}: {}", e.line, e.reason)))
}

/// One argument as a startup script takes it: in double quotes when it
/// has to be.
fn script_word(text: &str) -> String {
    let plain = !text.is_empty() && !text.contains([' ', '\t', '\n', '\r', '"']) && !text.starts_with('#');
    match plain {
        true => text.to_string(),
        false => format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"")),
    }
}

/// The note for a deprecated key that the startup script replaces: the
/// commands to write instead of what the config gives, or that the key
/// can simply go.
fn deprecation(key: &str, commands: &[String], more: &str) -> String {
    let instead = match commands {
        [] => "the bot does the same without it: leave it out".to_string(),
        [command] => format!("write the startup script command `{command}` instead (see `startup`)"),
        commands => format!(
            "write these startup script commands instead (see `startup`): `{}`",
            commands.join("`, `")
        ),
    };
    format!("`{key}` is deprecated; {instead}{more}")
}

/// The note for `persist`: its `rlv` and `override` keys as the setting
/// commands they are, and what is held at the start as a `persist`
/// command, which comes after the setting commands.
fn persist_note(given: &toml::Value, setting: Persist, rlv: RlvPersist, overridden: PersistOverride) -> String {
    let mut commands = Vec::new();
    let table = given.as_table();
    if table.is_some_and(|table| table.contains_key("rlv")) {
        let word = if rlv == RlvPersist::Follow { "follow" } else { "drop" };
        commands.push(format!("rlv persist {word}"));
    }
    if table.is_some_and(|table| table.contains_key("override")) {
        commands.push(format!("rlv persist override {}", overridden.words().replace(", ", " ")));
    }
    let mut more = "";
    if let Persist::On { position, sit } = setting {
        let word = |source| if source == Source::Cur { "cur" } else { "cfg" };
        commands.push(format!("persist {} {}", word(position), word(sit)));
        more = "; `persist` goes after the setting commands";
    }
    deprecation("persist", &commands, more)
}

/// The note for `perms`: each kind's rule as `perms autoaccept`, and its
/// exceptions as `perms revoke`, which only a kind whose rule is `all` has
/// a command for.
fn perms_note(rules: &Rules) -> String {
    let words = |entries: &[Entry]| {
        entries
            .iter()
            .map(|entry| script_word(&entry.to_string()))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut commands = Vec::new();
    let mut lost = Vec::new();
    for kind in Kind::ALL {
        let exceptions = rules.exceptions(kind);
        match rules.rule(kind) {
            Rule::All => {
                commands.push(format!("perms autoaccept {kind} all"));
                if !exceptions.is_empty() {
                    commands.push(format!("perms revoke {kind} {}", words(exceptions)));
                }
            }
            Rule::List(entries) => {
                if !entries.is_empty() {
                    commands.push(format!("perms autoaccept {kind} {}", words(entries)));
                }
                if !exceptions.is_empty() {
                    lost.push(format!("`{kind}`"));
                }
            }
        }
    }
    let more = match lost.is_empty() {
        true => String::new(),
        false => format!(
            "; the exceptions for {} cannot be written in the startup script: \
             `perms revoke` makes an exception only while the kind's rule is `all`",
            lost.join(", ")
        ),
    };
    deprecation("perms", &commands, &more)
}

/// The note for `autoreply`: the text, and the pause when the table gives
/// one.
fn autoreply_note(given: &toml::Value, auto: &AutoreplyConfig) -> String {
    let mut commands = vec![format!("autoreply message {}", script_word(&auto.message))];
    if given.as_table().is_some_and(|table| table.contains_key("pause")) {
        commands.push(format!("autoreply pause {}", autoreply::format_duration(auto.pause)));
    }
    deprecation("autoreply", &commands, "")
}

/// `a`, `a and b` or `a, b and c`.
fn listed(words: &[String]) -> String {
    match words {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => words.concat(),
    }
}

/// What is wrong with a config that has the tables of these modules, which
/// this program is built without: each is named, with both ways out.
fn missing_modules(missing: &[&str]) -> Option<String> {
    match missing {
        [] => None,
        [one] => Some(format!(
            "the config has an `[{one}]` table, but this rslbot is built without the `{one}` module: \
             remove the table, or use an rslbot built with `{one}`"
        )),
        several => {
            let tables: Vec<String> = several.iter().map(|name| format!("`[{name}]`")).collect();
            let modules: Vec<String> = several.iter().map(|name| format!("`{name}`")).collect();
            Some(format!(
                "the config has {} tables, but this rslbot is built without the {} modules: \
                 remove the tables, or use an rslbot built with them",
                listed(&tables),
                listed(&modules)
            ))
        }
    }
}

/// Reads the config file at `path`, and the startup script it names.
pub fn load(path: &Path) -> Result<Loaded, ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|e| ConfigError(format!("cannot read {}: {e}", path.display())))?;
    let mut loaded = parse(&text).map_err(|e| ConfigError(format!("{}: {e}", path.display())))?;
    if let Some(file) = &loaded.config.startup_file {
        loaded.config.startup = std::fs::read_to_string(file)
            .map_err(|e| ConfigError(format!("`startup_file`: cannot read {}: {e}", file.display())))
            .and_then(|text| script("startup_file", &text))
            .map_err(|e| ConfigError(format!("{}: {e}", path.display())))?;
    }
    if let Some(dir) = &loaded.config.sounds_dir {
        sounds_dir_is_a_directory(dir).map_err(|e| ConfigError(format!("{}: {e}", path.display())))?;
    }
    Ok(loaded)
}

/// Whether `sounds_dir` names a directory: its files are not looked at.
fn sounds_dir_is_a_directory(dir: &Path) -> Result<(), ConfigError> {
    match std::fs::metadata(dir) {
        Ok(found) if found.is_dir() => Ok(()),
        Ok(_) => err(format!("`sounds_dir`: {} is not a directory", dir.display())),
        Err(e) => err(format!("`sounds_dir`: cannot open {}: {e}", dir.display())),
    }
}

/// Reads the text of a config file. A `startup_file` is not read.
pub fn parse(text: &str) -> Result<Loaded, ConfigError> {
    let raw: Raw = toml::from_str(text).map_err(|e| ConfigError(e.message().to_string()))?;
    // Before anything else of the config: what is said of a table whose
    // module is missing does not depend on what else is wrong.
    let tables = [
        ("web", raw.web.is_some(), cfg!(feature = "web")),
        ("xmpp", raw.xmpp.is_some(), cfg!(feature = "xmpp")),
    ];
    let missing: Vec<&str> = tables
        .iter()
        .filter(|(_, given, built)| *given && !built)
        .map(|(name, ..)| *name)
        .collect();
    if let Some(error) = missing_modules(&missing) {
        return err(error);
    }

    let login_url = raw.login_url.unwrap_or_else(|| DEFAULT_LOGIN_URL.to_string());
    let rest = login_url.strip_prefix("http://").or_else(|| login_url.strip_prefix("https://"));
    if !rest.is_some_and(|r| !r.is_empty() && !r.starts_with('/')) {
        return err("`login_url` must be an http or https URL");
    }

    let user = required(raw.user, "user")?;
    let words: Vec<&str> = user.split_whitespace().collect();
    let (first_name, last_name) = match words[..] {
        [first] => (first.to_string(), "Resident".to_string()),
        [first, last] => (first.to_string(), last.to_string()),
        [] => return err("`user` must not be empty"),
        _ => return err("`user` must be `First Last` or a single word"),
    };

    let password_hash = match (raw.password, raw.password_hash) {
        (Some(_), Some(_)) => return err("`password` and `password_hash` are both set; use only one"),
        (None, None) => return err("one of `password` or `password_hash` is required"),
        (Some(plain), None) => {
            if plain.is_empty() {
                return err("`password` must not be empty");
            }
            hash_password(&plain)
        }
        (None, Some(hash)) => {
            if !is_password_hash(&hash) {
                return err("`password_hash` must be `$1$` followed by 32 lowercase hex digits, \
                     as printed by `rslbot hash`");
            }
            hash
        }
    };

    let place = match (raw.region, raw.position, raw.start) {
        (Some(_), Some(_), Some(_)) | (Some(_), None, Some(_)) | (None, Some(_), Some(_)) => {
            return err("`start` cannot be combined with `region` and `position`; use one or the other")
        }
        (Some(_), None, None) => return err("`region` needs `position` as well"),
        (None, Some(_), None) => return err("`position` needs `region` as well"),
        (Some(region), Some(position), None) => {
            let name = region.trim().to_string();
            if name.is_empty() {
                return err("`region` must not be empty");
            }
            let position = match position[..] {
                [x, y, z] if position.iter().all(|v| v.is_finite()) => [x as f32, y as f32, z as f32],
                _ => return err("`position` must be an array of three finite numbers [x, y, z]"),
            };
            Place::Region { name, position }
        }
        (None, None, start) => match start.as_deref() {
            None | Some("latest") => Place::Latest,
            Some("home") => Place::Home,
            Some(_) => return err("`start` must be \"home\" or \"latest\""),
        },
    };

    let mut deprecated = Vec::new();
    if raw.object.is_some() {
        deprecated.push("`object` is deprecated; write the same value as `sit`".to_string());
    }
    let sit = match (raw.sit, raw.object) {
        (Some(_), Some(_)) => return err("`sit` and `object` are both set; use only `sit`"),
        (None, None) => None,
        (Some(sit), None) => match sit.trim() {
            "ground" => Some(Sit::Ground),
            object => {
                Some(Sit::Object(Uuid::parse_str(object).map_err(|_| {
                    ConfigError("`sit` must be the UUID of an object or \"ground\"".to_string())
                })?))
            }
        },
        (None, Some(object)) => Some(Sit::Object(
            Uuid::parse_str(object.trim()).map_err(|_| ConfigError("`object` is not a valid UUID".to_string()))?,
        )),
    };

    let persist_given = raw.persist.clone();
    let (persist, rlv_persist, persist_override) = persist(raw.persist)?;
    if let Some(given) = &persist_given {
        deprecated.push(persist_note(given, persist, rlv_persist, persist_override));
    }
    let logs = logs(raw.logs, raw.log_chat, raw.log_im, &mut deprecated)?;
    let fetch_offline_im = flag(raw.fetch_offline_im, "fetch_offline_im")?;
    let socket = flag(raw.socket, "socket")?;
    let requesttp_timeout = match raw.requesttp_timeout.as_ref().map(number) {
        None => DEFAULT_REQUESTTP_TIMEOUT,
        // Up to a year; beyond that the number is a mistake.
        Some(Some(minutes)) if minutes > 0.0 && minutes <= 525_600.0 => Duration::from_secs_f64(minutes * 60.0),
        Some(_) => return err("`requesttp_timeout` must be a number of minutes greater than zero"),
    };
    let scan_distance = match raw.scan_distance.as_ref().map(number) {
        None => None,
        Some(Some(metres)) if (1.0..=MAX_SCAN_DISTANCE).contains(&metres) => Some(metres as f32),
        Some(_) => return err("`scan_distance` must be a number of metres from 1 to 1024"),
    };
    let restore_attachments = flag_or(raw.restore_attachments, "restore_attachments", true)?;
    let rlv_given = raw.rlv.is_some();
    let rlv = flag(raw.rlv, "rlv")?;
    if rlv_given {
        let commands = if rlv { vec!["rlv mode on".to_string()] } else { Vec::new() };
        deprecated.push(deprecation("rlv", &commands, ""));
    }
    let perms_given = raw.perms.is_some();
    let perms = perms(raw.perms)?;
    if perms_given {
        deprecated.push(perms_note(&perms));
    }
    #[cfg(feature = "xmpp")]
    let xmpp = xmpp(raw.xmpp)?;
    #[cfg(feature = "web")]
    let web = web(raw.web)?;
    let autoreply_given = raw.autoreply.clone();
    let autoreply = autoreply(raw.autoreply)?;
    if let (Some(given), Some(auto)) = (&autoreply_given, &autoreply) {
        deprecated.push(autoreply_note(given, auto));
    }
    let payments = payments(raw.payments)?;
    if payments.as_ref().is_some_and(|p| p.limit.is_some()) && logs.transactions.is_none() {
        return err("`payments.limit` is a number, which needs `transactions` in the table `[logs]`: \
             the limit is kept in that file, so that a restart does not renew it");
    }
    let (startup, startup_file) = match (raw.startup, raw.startup_file) {
        (Some(_), Some(_)) => return err("`startup` and `startup_file` are both set; use only one"),
        (None, None) => (Vec::new(), None),
        (Some(toml::Value::String(text)), None) => (script("startup", &text)?, None),
        (Some(_), None) => return err("`startup` must be a string holding the startup script, one command per line"),
        (None, Some(toml::Value::String(path))) if !path.is_empty() => (Vec::new(), Some(PathBuf::from(path))),
        (None, Some(_)) => return err("`startup_file` must be a non-empty file path"),
    };
    let sounds_dir = match raw.sounds_dir {
        None => None,
        Some(toml::Value::String(path)) if !path.is_empty() => Some(PathBuf::from(path)),
        Some(_) => return err("`sounds_dir` must be the path of a directory of sound files, a non-empty string"),
    };

    let config = Config {
        login_url,
        first_name,
        last_name,
        password_hash,
        place,
        sit,
        persist,
        logs,
        fetch_offline_im,
        socket,
        requesttp_timeout,
        scan_distance,
        restore_attachments,
        rlv,
        rlv_persist,
        persist_override,
        perms,
        autoreply,
        payments,
        startup,
        startup_file,
        sounds_dir,
    };
    Ok(Loaded {
        config,
        #[cfg(feature = "xmpp")]
        xmpp,
        #[cfg(feature = "web")]
        web,
        deprecated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBJECT: &str = "11111111-2222-3333-4444-555555555555";

    fn base() -> String {
        format!(
            "user = \"Sit Bot\"\npassword = \"secret\"\nregion = \"Target\"\n\
             position = [128.0, 128.5, 25]\nsit = \"{OBJECT}\"\n"
        )
    }

    fn rejected(text: &str) -> String {
        parse(text).unwrap_err().0
    }

    #[test]
    fn minimal_config_uses_agni() {
        let cfg = parse(&base()).unwrap();
        assert_eq!(cfg.login_url, DEFAULT_LOGIN_URL);
        assert_eq!((cfg.first_name.as_str(), cfg.last_name.as_str()), ("Sit", "Bot"));
        assert_eq!(cfg.password_hash, "$1$5ebe2294ecd0e0f08eab7690d2a6ee69");
        assert_eq!(
            cfg.place,
            Place::Region {
                name: "Target".to_string(),
                position: [128.0, 128.5, 25.0]
            }
        );
        assert_eq!(cfg.sit, Some(Sit::Object(Uuid::parse_str(OBJECT).unwrap())));
        assert!(cfg.deprecated.is_empty());
    }

    /// `base()` without the lines of the given keys.
    fn without(keys: &[&str]) -> String {
        base()
            .lines()
            .filter(|l| !keys.iter().any(|k| l.starts_with(k)))
            .map(|l| format!("{l}\n"))
            .collect()
    }

    #[test]
    fn account_alone_is_a_config() {
        let cfg = parse(&without(&["region", "position", "sit"])).unwrap();
        assert_eq!((cfg.place.clone(), cfg.sit, cfg.deprecated.is_empty()), (Place::Latest, None, true));
    }

    #[test]
    fn start_names_the_login_location() {
        let bare = without(&["region", "position"]);
        assert_eq!(parse(&(bare.clone() + "start = \"latest\"\n")).unwrap().place, Place::Latest);
        assert_eq!(parse(&(bare.clone() + "start = \"home\"\n")).unwrap().place, Place::Home);
        for bad in ["last", "Home", "", "uri:Target&1&2&3"] {
            let msg = rejected(&(bare.clone() + &format!("start = \"{bad}\"\n")));
            assert!(
                msg.contains("`start`") && msg.contains("\"home\"") && msg.contains("\"latest\""),
                "{msg}"
            );
        }
    }

    #[test]
    fn rejects_start_with_a_region() {
        for text in [base(), without(&["region"]), without(&["position"])] {
            let msg = rejected(&(text + "start = \"home\"\n"));
            assert!(msg.contains("`start`") && msg.contains("`region`"), "{msg}");
        }
    }

    #[test]
    fn region_and_position_come_as_a_pair() {
        for missing in ["region", "position"] {
            let msg = rejected(&without(&[missing]));
            assert!(msg.contains("`region`") && msg.contains("`position`"), "{msg}");
        }
        assert!(rejected(&base().replace("\"Target\"", "\"  \"")).contains("`region`"));
    }

    #[test]
    fn sit_is_an_object_or_the_ground() {
        let cfg = parse(&base().replace(OBJECT, "ground")).unwrap();
        assert_eq!(cfg.sit, Some(Sit::Ground));
        for bad in ["not-a-uuid", "Ground", ""] {
            let msg = rejected(&base().replace(OBJECT, bad));
            assert!(msg.contains("`sit`") && !msg.contains("`object`"), "{msg}");
        }
    }

    #[test]
    fn object_is_the_old_spelling_of_sit() {
        let old = parse(&base().replace("sit = ", "object = ")).unwrap();
        assert_eq!(old.deprecated, ["`object` is deprecated; write the same value as `sit`"]);
        let new = parse(&base()).unwrap();
        assert_eq!(
            Loaded {
                deprecated: Vec::new(),
                ..old
            },
            new
        );
        // The new value belongs to the new key.
        let msg = rejected(&base().replace("sit = ", "object = ").replace(OBJECT, "ground"));
        assert!(msg.contains("`object`"), "{msg}");
    }

    #[test]
    fn rejects_both_seat_keys() {
        let msg = rejected(&(base() + &format!("object = \"{OBJECT}\"\n")));
        assert!(msg.contains("`sit`") && msg.contains("`object`"), "{msg}");
    }

    fn held(position: Source, sit: Source) -> Persist {
        Persist::On { position, sit }
    }

    #[test]
    fn persist_is_off_by_default() {
        assert_eq!(parse(&base()).unwrap().persist, Persist::Off);
    }

    #[test]
    fn persist_takes_one_word_for_both_values() {
        let parsed = |value: &str| parse(&(base() + &format!("persist = {value}\n"))).unwrap().persist;
        assert_eq!(parsed("\"cur\""), held(Source::Cur, Source::Cur));
        assert_eq!(parsed("\"cfg\""), held(Source::Cfg, Source::Cfg));
        assert_eq!(parsed("\"off\""), Persist::Off);
        assert_eq!(parsed("false"), Persist::Off);
    }

    #[test]
    fn persist_takes_an_array_of_position_and_sit() {
        let cfg = parse(&(base() + "persist = [\"cfg\", \"cur\"]\n")).unwrap();
        assert_eq!(cfg.persist, held(Source::Cfg, Source::Cur));
    }

    #[test]
    fn persist_takes_a_table() {
        let cfg = parse(&(base() + "[persist]\nposition = \"cur\"\nsit = \"cfg\"\n")).unwrap();
        assert_eq!(cfg.persist, held(Source::Cur, Source::Cfg));
        // A key that is left out is "cur".
        let cfg = parse(&(base() + "[persist]\nsit = \"cfg\"\n")).unwrap();
        assert_eq!(cfg.persist, held(Source::Cur, Source::Cfg));
        let cfg = parse(&(base() + "[persist]\nposition = \"cfg\"\n")).unwrap();
        assert_eq!(cfg.persist, held(Source::Cfg, Source::Cur));
    }

    fn table(keys: &str) -> Loaded {
        parse(&(base() + "[persist]\n" + keys)).unwrap()
    }

    #[test]
    fn a_persist_table_holds_something_only_when_it_says_so() {
        // Nothing to hold at the start: as `persist = "off"`.
        assert_eq!(table("").persist, Persist::Off);
        assert_eq!(table("atstart = false\n").persist, Persist::Off);
        assert_eq!(table("rlv = \"follow\"\n").persist, Persist::Off);
        // `atstart` alone is "cur" for both.
        assert_eq!(table("atstart = true\n").persist, held(Source::Cur, Source::Cur));
        // `position` and `sit` imply it, and may say so as well.
        assert_eq!(table("atstart = true\nsit = \"cfg\"\n").persist, held(Source::Cur, Source::Cfg));
        assert_eq!(table("sit = \"cfg\"\nrlv = \"follow\"\n").persist, held(Source::Cur, Source::Cfg));
    }

    #[test]
    fn the_persist_override_setting_comes_from_the_table_only() {
        let setting = |sit, tp| PersistOverride { sit, tp };
        let table = |keys: &str| parse(&(base() + "[persist]\n" + keys)).unwrap();
        // Not mentioned: empty, whatever the form of `persist`.
        assert_eq!(parse(&base()).unwrap().persist_override, setting(false, false));
        for form in [
            "persist = \"cfg\"\n",
            "persist = [\"cfg\", \"cur\"]\n",
            "[persist]\nsit = \"cfg\"\n",
        ] {
            assert_eq!(parse(&(base() + form)).unwrap().persist_override, setting(false, false), "{form}");
        }
        assert_eq!(table("override = []\n").persist_override, setting(false, false));
        // One word, or an array in which each counts once.
        let teleports = table("sit = \"cfg\"\noverride = \"tp\"\n");
        assert_eq!(teleports.persist_override, setting(false, true));
        assert_eq!(teleports.persist, held(Source::Cur, Source::Cfg));
        assert_eq!(table("override = \"sit\"\n").persist_override, setting(true, false));
        assert_eq!(table("override = [\"sit\", \"tp\"]\n").persist_override, setting(true, true));
        assert_eq!(
            table("override = [\"tp\", \"sit\", \"tp\"]\n").persist_override,
            setting(true, true)
        );
        // It says nothing about `atstart`, and leaves the RLV persist setting alone.
        let alone = table("override = \"sit\"\n");
        assert_eq!((alone.persist, alone.rlv_persist), (Persist::Off, RlvPersist::Drop));
        assert_eq!(table("rlv = \"follow\"\noverride = \"tp\"\n").rlv_persist, RlvPersist::Follow);
        assert_eq!(setting(false, false).words(), "none");
        assert_eq!(setting(true, true).words(), "sit, tp");
    }

    #[test]
    fn a_bad_persist_override_is_rejected() {
        for value in ["\"stand\"", "true", "[\"tp\", \"home\"]", "[1]", "\"TP\"", "{ sit = true }"] {
            let reason = parse(&(base() + &format!("[persist]\noverride = {value}\n"))).unwrap_err().0;
            assert!(
                reason.contains("`persist.override`") && reason.contains("\"sit\"") && reason.contains("\"tp\""),
                "{value}: {reason}"
            );
        }
        // The message about an unknown key names the new one too.
        let reason = parse(&(base() + "[persist]\nlocation = \"cur\"\n")).unwrap_err().0;
        assert!(reason.contains("`override`"), "{reason}");
    }

    #[test]
    fn the_rlv_persist_setting_comes_from_the_table_only() {
        assert_eq!(parse(&base()).unwrap().rlv_persist, RlvPersist::Drop);
        for form in ["\"cfg\"", "\"off\"", "false", "[\"cur\", \"cfg\"]"] {
            let cfg = parse(&(base() + &format!("persist = {form}\n"))).unwrap();
            assert_eq!(cfg.rlv_persist, RlvPersist::Drop, "{form}");
        }
        assert_eq!(table("sit = \"cfg\"\n").rlv_persist, RlvPersist::Drop);
        assert_eq!(table("rlv = \"drop\"\n").rlv_persist, RlvPersist::Drop);
        assert_eq!(table("rlv = \"follow\"\n").rlv_persist, RlvPersist::Follow);
        assert_eq!(table("sit = \"cfg\"\nrlv = \"follow\"\n").rlv_persist, RlvPersist::Follow);
        // It does not switch RLV on.
        assert!(!table("rlv = \"follow\"\n").rlv);
    }

    #[test]
    fn rejects_persist_tables_that_contradict_themselves() {
        let msg = rejected(&(base() + "[persist]\natstart = false\nsit = \"cfg\"\n"));
        assert!(msg.contains("`persist.atstart`") && msg.contains("`persist.sit`"), "{msg}");
        let msg = rejected(&(base() + "[persist]\natstart = false\nposition = \"cur\"\n"));
        assert!(msg.contains("`persist.atstart`") && msg.contains("`persist.position`"), "{msg}");
        for bad in ["\"yes\"", "1", "\"cur\""] {
            let msg = rejected(&(base() + &format!("[persist]\natstart = {bad}\n")));
            assert!(msg.contains("`persist.atstart`"), "{bad}: {msg}");
        }
        for bad in ["\"keep\"", "true", "\"Follow\"", "\"\""] {
            let msg = rejected(&(base() + &format!("[persist]\nrlv = {bad}\n")));
            assert!(
                msg.contains("`persist.rlv`") && msg.contains("\"drop\"") && msg.contains("\"follow\""),
                "{bad}: {msg}"
            );
        }
    }

    #[test]
    fn rlv_is_off_unless_enabled() {
        assert!(!parse(&base()).unwrap().rlv);
        assert!(!parse(&(base() + "rlv = false\n")).unwrap().rlv);
        assert!(parse(&(base() + "rlv = true\n")).unwrap().rlv);
        for bad in ["\"on\"", "1", "\"follow\""] {
            let msg = rejected(&(base() + &format!("rlv = {bad}\n")));
            assert!(msg.contains("`rlv`") && !msg.contains("persist"), "{bad}: {msg}");
        }
    }

    #[test]
    fn rejects_persist_values_only_the_command_takes() {
        for bad in ["\"last\"", "\"last_cmd\"", "\"Target/128/128/25\"", "true", "5", "\"Cur\"", "\"\""] {
            let msg = rejected(&(base() + &format!("persist = {bad}\n")));
            assert!(
                msg.contains("`persist`") && msg.contains("\"cfg\"") && msg.contains("\"off\""),
                "{bad}: {msg}"
            );
        }
    }

    #[test]
    fn rejects_malformed_persist_arrays() {
        for bad in [
            "[]",
            "[\"cur\"]",
            "[\"cur\", \"cfg\", \"cur\"]",
            "[\"cur\", \"off\"]",
            "[\"cur\", false]",
        ] {
            let msg = rejected(&(base() + &format!("persist = {bad}\n")));
            assert!(msg.contains("`persist`"), "{bad}: {msg}");
        }
    }

    #[test]
    fn rejects_malformed_persist_tables() {
        let msg = rejected(&(base() + "[persist]\nlocation = \"cur\"\n"));
        assert!(msg.contains("`persist`") && msg.contains("`location`"), "{msg}");
        let msg = rejected(&(base() + "[persist]\nsit = \"ground\"\n"));
        assert!(msg.contains("`persist.sit`"), "{msg}");
        let msg = rejected(&(base() + "[persist]\nposition = \"off\"\n"));
        assert!(msg.contains("`persist.position`"), "{msg}");
    }

    #[test]
    fn single_word_user_gets_resident() {
        let cfg = parse(&base().replace("Sit Bot", "sitbot")).unwrap();
        assert_eq!((cfg.first_name.as_str(), cfg.last_name.as_str()), ("sitbot", "Resident"));
    }

    #[test]
    fn password_hash_is_accepted_as_is() {
        let hash = "$1$5ebe2294ecd0e0f08eab7690d2a6ee69";
        let text = base().replace("password = \"secret\"", &format!("password_hash = '{hash}'"));
        assert_eq!(parse(&text).unwrap().password_hash, hash);
    }

    #[test]
    fn rejects_both_password_forms() {
        let text = base() + "password_hash = '$1$5ebe2294ecd0e0f08eab7690d2a6ee69'\n";
        let msg = rejected(&text);
        assert!(msg.contains("`password`") && msg.contains("`password_hash`"), "{msg}");
    }

    #[test]
    fn rejects_neither_password_form() {
        let msg = rejected(&base().replace("password = \"secret\"\n", ""));
        assert!(msg.contains("`password`") && msg.contains("`password_hash`"), "{msg}");
    }

    #[test]
    fn rejects_malformed_password_hash() {
        for bad in ["5ebe2294ecd0e0f08eab7690d2a6ee69", "$1$5EBE2294ECD0E0F08EAB7690D2A6EE69", "$1$abc"] {
            let text = base().replace("password = \"secret\"", &format!("password_hash = '{bad}'"));
            assert!(rejected(&text).contains("`password_hash`"));
        }
    }

    #[test]
    fn rejects_unknown_key() {
        let msg = rejected(&(base() + "regoin = \"x\"\n"));
        assert!(msg.contains("regoin"), "{msg}");
    }

    #[test]
    fn only_the_user_is_required_by_name() {
        assert!(rejected(&without(&["user"])).contains("`user`"));
        assert_eq!(parse(&without(&["sit"])).unwrap().sit, None);
    }

    #[test]
    fn rejects_three_word_user() {
        assert!(rejected(&base().replace("Sit Bot", "A B C")).contains("`user`"));
    }

    #[test]
    fn rejects_bad_object_uuid() {
        let msg = rejected(&base().replace("sit = ", "object = ").replace(OBJECT, "not-a-uuid"));
        assert!(msg.contains("`object`"), "{msg}");
    }

    #[test]
    fn rejects_bad_login_url() {
        for bad in ["ftp://example.com/", "login.example.com", "http://"] {
            let text = base() + &format!("login_url = \"{bad}\"\n");
            assert!(rejected(&text).contains("`login_url`"), "{bad}");
        }
    }

    #[test]
    fn rejects_bad_position() {
        for bad in ["[1.0, 2.0]", "[1.0, 2.0, 3.0, 4.0]", "[1.0, 2.0, inf]", "[1.0, nan, 3.0]"] {
            let text = base().replace("[128.0, 128.5, 25]", bad);
            assert!(rejected(&text).contains("`position`"), "{bad}");
        }
    }

    #[test]
    fn message_logging_is_off_by_default() {
        let cfg = parse(&base()).unwrap();
        assert_eq!((cfg.logs.clone(), cfg.fetch_offline_im), (LogPaths::default(), false));
    }

    fn log(path: &str, key: &'static str) -> Option<LogPath> {
        Some(LogPath {
            path: PathBuf::from(path),
            key,
        })
    }

    #[test]
    fn accepts_message_logging_keys() {
        let text = base() + "log_chat = \"chat.tsv\"\nlog_im = \"/var/log/im.tsv\"\nfetch_offline_im = true\n";
        let cfg = parse(&text).unwrap();
        assert_eq!(cfg.logs.chat, log("chat.tsv", "log_chat"));
        assert_eq!(cfg.logs.im, log("/var/log/im.tsv", "log_im"));
        assert!(cfg.fetch_offline_im);
    }

    #[test]
    fn all_three_log_files() {
        let text = base() + "[logs]\nchat = \"chat.tsv\"\nim = \"im.tsv\"\ntransactions = \"transactions.tsv\"\n";
        let cfg = parse(&text).unwrap();
        assert_eq!(
            cfg.logs,
            LogPaths {
                chat: log("chat.tsv", "logs.chat"),
                im: log("im.tsv", "logs.im"),
                group: None,
                transactions: log("transactions.tsv", "logs.transactions"),
            }
        );
        assert!(cfg.deprecated.is_empty());
    }

    #[test]
    fn all_four_log_files() {
        let text = base() + "[logs]\nchat = \"chat.tsv\"\nim = \"im.tsv\"\ngroup = \"group.tsv\"\ntransactions = \"transactions.tsv\"\n";
        let cfg = parse(&text).unwrap();
        assert_eq!(
            cfg.logs,
            LogPaths {
                chat: log("chat.tsv", "logs.chat"),
                im: log("im.tsv", "logs.im"),
                group: log("group.tsv", "logs.group"),
                transactions: log("transactions.tsv", "logs.transactions"),
            }
        );
    }

    #[test]
    fn group_log_only() {
        let cfg = parse(&(base() + "[logs]\ngroup = \"group.tsv\"\n")).unwrap();
        assert_eq!(
            cfg.logs,
            LogPaths {
                group: log("group.tsv", "logs.group"),
                ..LogPaths::default()
            }
        );
        for text in ["[logs]\ngroup = \"\"\n", "[logs]\ngroup = 1\n"] {
            assert!(rejected(&(base() + text)).contains("`logs.group`"), "{text}");
        }
    }

    #[test]
    fn invitations_in_the_deprecated_table() {
        let text = base() + "[perms.autoaccept]\ngroup = [\"Jane Doe\", \"11111111-2222-3333-4444-555555555555\"]\n";
        let cfg = parse(&text).unwrap();
        let wanted = Rule::List(vec![
            Entry::parse("Jane Doe").unwrap(),
            Entry::parse("11111111-2222-3333-4444-555555555555").unwrap(),
        ]);
        assert_eq!(*cfg.perms.rule(Kind::Group), wanted);
        let said = notes("[perms.autoaccept]\ngroup = [\"Jane Doe\", \"11111111-2222-3333-4444-555555555555\"]\n");
        let command = "perms autoaccept group \"Jane Doe\" 11111111-2222-3333-4444-555555555555";
        assert!(said[0].contains(&format!("`{command}`")), "{}", said[0]);
        assert!(startup::parse(command).is_ok());
    }

    #[test]
    fn old_log_keys_are_deprecated_spellings() {
        let text = base() + "log_chat = \"chat.tsv\"\nlog_im = \"im.tsv\"\n";
        let cfg = parse(&text).unwrap();
        assert_eq!(cfg.logs.chat, log("chat.tsv", "log_chat"));
        assert_eq!(cfg.logs.im, log("im.tsv", "log_im"));
        assert_eq!(
            cfg.deprecated,
            [
                "`log_chat` is deprecated; write `chat = \"chat.tsv\"` in the table `[logs]` instead \
                 (the table goes after the keys that are not in a table)",
                "`log_im` is deprecated; write `im = \"im.tsv\"` in the table `[logs]` instead \
                 (the table goes after the keys that are not in a table)",
            ]
        );
    }

    #[test]
    fn old_and_new_key_for_different_files() {
        let text = base() + "log_chat = \"chat.tsv\"\n[logs]\nim = \"im.tsv\"\n";
        let cfg = parse(&text).unwrap();
        assert_eq!(cfg.logs.chat, log("chat.tsv", "log_chat"));
        assert_eq!(cfg.logs.im, log("im.tsv", "logs.im"));
        assert_eq!(cfg.deprecated.len(), 1);
        assert!(cfg.deprecated[0].starts_with("`log_chat` is deprecated"));
    }

    #[test]
    fn rejects_empty_log_paths() {
        for (text, key) in [
            ("log_chat = \"\"\n", "`log_chat`"),
            ("[logs]\nchat = \"\"\n", "`logs.chat`"),
            ("[logs]\nchat = 3\n", "`logs.chat`"),
            ("[logs]\ntransactions = \"\"\n", "`logs.transactions`"),
            ("logs = \"chat.tsv\"\n", "`logs`"),
        ] {
            assert!(rejected(&(base() + text)).contains(key), "{text}");
        }
    }

    #[test]
    fn rejects_both_spellings_of_one_log_file() {
        let text = base() + "log_chat = \"chat.tsv\"\n[logs]\nchat = \"chat.tsv\"\n";
        let error = rejected(&text);
        assert!(error.contains("`log_chat`") && error.contains("`logs.chat`"), "{error}");
        let text = base() + "log_im = \"a.tsv\"\n[logs]\nim = \"b.tsv\"\n";
        assert!(rejected(&text).contains("`logs.im`"));
    }

    #[test]
    fn rejects_unknown_keys_in_the_logs_table() {
        let error = rejected(&(base() + "[logs]\npayments = \"pay.tsv\"\n"));
        assert!(error.contains("`logs.payments`") && error.contains(LOGS_KEYS), "{error}");
        assert!(error.contains("`chat`, `im`, `group` and `transactions`"), "{error}");
    }

    #[test]
    fn control_socket_is_off_unless_enabled() {
        assert!(!parse(&base()).unwrap().socket);
        assert!(!parse(&(base() + "socket = false\n")).unwrap().socket);
        assert!(parse(&(base() + "socket = true\n")).unwrap().socket);
        assert!(rejected(&(base() + "socket = \"yes\"\n")).contains("`socket`"));
    }

    #[test]
    fn teleport_request_timeout_is_ten_minutes_unless_configured() {
        assert_eq!(parse(&base()).unwrap().requesttp_timeout, Duration::from_secs(600));
        let cfg = parse(&(base() + "requesttp_timeout = 30\n")).unwrap();
        assert_eq!(cfg.requesttp_timeout, Duration::from_secs(1800));
        let cfg = parse(&(base() + "requesttp_timeout = 0.5\n")).unwrap();
        assert_eq!(cfg.requesttp_timeout, Duration::from_secs(30));
        for bad in ["0", "-5", "\"soon\"", "true", "inf", "nan", "1e9"] {
            let text = base() + &format!("requesttp_timeout = {bad}\n");
            assert!(rejected(&text).contains("`requesttp_timeout`"), "{bad}");
        }
    }

    #[test]
    fn restore_attachments_is_on_unless_switched_off() {
        assert!(parse(&base()).unwrap().restore_attachments);
        assert!(parse(&(base() + "restore_attachments = true\n")).unwrap().restore_attachments);
        assert!(!parse(&(base() + "restore_attachments = false\n")).unwrap().restore_attachments);
        for bad in ["\"no\"", "0", "[false]"] {
            let text = base() + &format!("restore_attachments = {bad}\n");
            assert!(rejected(&text).contains("`restore_attachments`"), "{bad}");
        }
    }

    #[test]
    fn scan_distance_is_optional_and_bounded() {
        assert_eq!(parse(&base()).unwrap().scan_distance, None);
        assert_eq!(parse(&(base() + "scan_distance = 64\n")).unwrap().scan_distance, Some(64.0));
        assert_eq!(parse(&(base() + "scan_distance = 1.5\n")).unwrap().scan_distance, Some(1.5));
        assert_eq!(parse(&(base() + "scan_distance = 1024\n")).unwrap().scan_distance, Some(1024.0));
        for bad in ["0", "0.5", "5000", "-32", "\"far\"", "nan"] {
            let text = base() + &format!("scan_distance = {bad}\n");
            assert!(rejected(&text).contains("`scan_distance`"), "{bad}");
        }
    }

    /// The ```toml blocks of the README that hold a table this change
    /// brought: `[logs]` or `[payments]`.
    fn readme_fragments() -> Vec<&'static str> {
        let readme = include_str!("../../../README.md");
        readme
            .split("```toml\n")
            .skip(1)
            .filter_map(|rest| rest.split_once("```").map(|(block, _)| block))
            .filter(|block| block.contains("[logs]") || block.contains("[payments]"))
            .collect()
    }

    #[test]
    fn the_readmes_logs_and_payments_fragments_are_accepted() {
        let fragments = readme_fragments();
        assert!(fragments.len() >= 3, "{fragments:?}");
        for fragment in fragments {
            let cfg = parse(&(base() + fragment)).unwrap_or_else(|e| panic!("{fragment}: {e}"));
            assert!(cfg.deprecated.is_empty(), "{fragment}");
        }
    }

    // -------------------------------------------------------------- payments

    fn payments_of(table: &str) -> Result<Option<PaymentsConfig>, String> {
        let text = format!("{}[logs]\ntransactions = \"tx.tsv\"\n[payments]\n{table}", base());
        parse(&text).map(|cfg| cfg.payments.clone()).map_err(|e| e.0)
    }

    #[test]
    fn payments_are_off_without_their_table() {
        assert_eq!(parse(&base()).unwrap().payments, None);
    }

    #[test]
    fn payments_table() {
        let cfg = payments_of("limit = 1000\nlimit_renew = \"7d\"\nperms = [\"ctl\", \"web\", \"ctl\"]\n")
            .unwrap()
            .unwrap();
        assert_eq!(
            cfg,
            PaymentsConfig {
                limit: Some(1000),
                renew: Some(Duration::from_secs(7 * 86_400)),
                perms: [true, false, true, false],
                whitelist: None,
                blacklist: Vec::new(),
                unlimited: Vec::new(),
            }
        );
        let lists = payments_of(
            "limit = 0\nperms = []\nwhitelist = []\nblacklist = [\"John Roe\", \"john.roe\"]\n\
             unlimited_list = [\"Jane Doe\", \"11111111-2222-3333-4444-555555555555\"]\n",
        )
        .unwrap()
        .unwrap();
        assert_eq!(lists.limit, Some(0));
        assert_eq!(lists.perms, [false; 4]);
        assert_eq!(lists.whitelist, Some(Vec::new()));
        assert_eq!(lists.blacklist, [entry("John Roe")]);
        assert_eq!(lists.unlimited, [entry("Jane Doe"), entry(OBJECT)]);
    }

    #[test]
    fn unlimited_needs_no_transactions_file() {
        let text = base() + "[payments]\nlimit = \"unlimited\"\nperms = [\"ctl\"]\n";
        let cfg = parse(&text).unwrap();
        assert_eq!(cfg.payments.clone().unwrap().limit, None);
        assert_eq!(cfg.logs, LogPaths::default());
    }

    #[test]
    fn an_interface_that_is_not_switched_on_may_be_listed() {
        let cfg = payments_of("limit = 10\nperms = [\"ctl\", \"xmpp\"]\n").unwrap().unwrap();
        assert_eq!(cfg.perms, [true, true, false, false]);
    }

    #[test]
    fn handlers_may_pay() {
        let cfg = payments_of("limit = 1000\nperms = [\"ctl\", \"handler\"]\n").unwrap().unwrap();
        assert_eq!(cfg.perms, [true, false, false, true]);
        assert!(cfg.may(Interface::Handler) && cfg.may(Interface::Ctl) && !cfg.may(Interface::Web));
        assert_eq!(cfg.limit, Some(1000));
    }

    #[test]
    fn rejects_a_payments_table_without_its_mandatory_keys() {
        assert!(payments_of("perms = []\n").unwrap_err().contains("`payments.limit` is required"));
        assert!(payments_of("limit = 10\n").unwrap_err().contains("`payments.perms` is required"));
        assert!(payments_of("").unwrap_err().contains("is required"));
    }

    #[test]
    fn rejects_malformed_limits() {
        for bad in ["-1", "10.5", "\"1000\"", "\"none\"", "true", "2147483648"] {
            let error = payments_of(&format!("limit = {bad}\nperms = []\n")).unwrap_err();
            assert!(
                error.contains("`payments.limit`") && error.contains("\"unlimited\""),
                "{bad}: {error}"
            );
        }
        assert!(payments_of("limit = 2147483647\nperms = []\n").is_ok());
    }

    #[test]
    fn rejects_malformed_payment_perms() {
        for bad in ["\"web\"", "[\"ctl\", \"socket\"]", "[1]"] {
            let error = payments_of(&format!("limit = 10\nperms = {bad}\n")).unwrap_err();
            assert!(
                error.contains("`payments.perms`") && error.contains("\"ctl\", \"xmpp\", \"web\" and \"handler\""),
                "{bad}: {error}"
            );
        }
    }

    #[test]
    fn rejects_malformed_limit_renewals() {
        for bad in ["\"7 days\"", "\"0\"", "7", "\"400d\""] {
            let error = payments_of(&format!("limit = 10\nperms = []\nlimit_renew = {bad}\n")).unwrap_err();
            assert!(
                error.contains("`payments.limit_renew`") && error.contains("365 days"),
                "{bad}: {error}"
            );
        }
    }

    #[test]
    fn rejects_a_limit_without_a_transactions_file() {
        let error = rejected(&(base() + "[payments]\nlimit = 1000\nperms = [\"ctl\"]\n"));
        assert!(error.contains("`payments.limit`") && error.contains("`[logs]`") && error.contains("`transactions`"));
    }

    #[test]
    fn rejects_malformed_payment_lists() {
        for (bad, key) in [
            ("whitelist = \"Jane Doe\"", "`payments.whitelist`"),
            ("blacklist = [42]", "`payments.blacklist`"),
            ("unlimited_list = [\"Jane Mary Doe\"]", "`payments.unlimited_list`"),
        ] {
            let error = payments_of(&format!("limit = 10\nperms = []\n{bad}\n")).unwrap_err();
            assert!(error.contains(key), "{bad}: {error}");
        }
    }

    #[test]
    fn rejects_an_entry_on_the_blacklist_and_on_another_list() {
        let error = payments_of("limit = 10\nperms = []\nblacklist = [\"Jane Doe\"]\nwhitelist = [\"jane.doe\"]\n").unwrap_err();
        assert!(
            error.contains("`payments.blacklist`") && error.contains("`payments.whitelist`") && error.contains("Jane Doe"),
            "{error}"
        );
        let error = payments_of("limit = 10\nperms = []\nblacklist = [\"Jane Doe\"]\nunlimited_list = [\"Jane Doe\"]\n").unwrap_err();
        assert!(error.contains("`payments.unlimited_list`"), "{error}");
    }

    #[test]
    fn rejects_unknown_keys_in_the_payments_table() {
        let error = payments_of("limit = 10\nperms = []\nmax = 100\n").unwrap_err();
        assert!(error.contains("`payments.max`") && error.contains(PAYMENTS_KEYS), "{error}");
        assert!(rejected(&(base() + "payments = 3\n")).contains("`payments`"));
    }

    #[test]
    fn rejects_bad_message_logging_keys() {
        for key in ["log_chat", "log_im"] {
            assert!(rejected(&(base() + &format!("{key} = \"\"\n"))).contains(&format!("`{key}`")));
            assert!(rejected(&(base() + &format!("{key} = 5\n"))).contains(&format!("`{key}`")));
        }
        assert!(rejected(&(base() + "fetch_offline_im = \"yes\"\n")).contains("`fetch_offline_im`"));
    }

    #[test]
    fn rejects_invalid_toml() {
        assert!(parse("user = ").is_err());
    }

    #[test]
    fn example_file_is_valid() {
        let cfg = parse(include_str!("../../../russelbot.example.toml")).unwrap();
        assert_eq!(cfg.login_url, "http://127.0.0.1:9000/");
        assert_eq!(
            cfg.place,
            Place::Region {
                name: "Target".to_string(),
                position: [128.0, 128.0, 25.0]
            }
        );
        assert_eq!(cfg.sit, Some(Sit::Object(Uuid::nil())));
        assert!(cfg.deprecated.is_empty());
        assert_eq!(cfg.persist, Persist::Off);
        assert!(!cfg.rlv);
        assert_eq!(cfg.rlv_persist, RlvPersist::Drop);
        assert!(cfg.startup.is_empty() && cfg.startup_file.is_none());
    }

    #[test]
    fn example_file_is_valid_with_its_startup_script_enabled() {
        let text = include_str!("../../../russelbot.example.toml");
        // The block from `# startup = '''` to `# '''`, without its `# `.
        let start = text.find("\n# startup = '''\n").expect("the example has a startup script");
        let end = start + text[start + 1..].find("\n# '''\n").expect("the script ends") + "\n# '''\n".len();
        let block: Vec<&str> = text[start..=end]
            .lines()
            .map(|line| line.strip_prefix("# ").unwrap_or(line))
            .collect();
        let enabled = format!("{}{}\n{}", &text[..start], block.join("\n"), &text[end + 1..]);
        let cfg = parse(&enabled).unwrap();
        let commands: Vec<&str> = cfg.startup.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(
            commands,
            [
                "rlv mode on",
                "rlv persist follow",
                "rlv persist override sit tp",
                "perms autoaccept tp \"Jane Doe\"",
                "perms autoaccept inventory \"Owner Resident\" 11111111-2222-3333-4444-555555555555",
                "perms autoaccept anim all",
                "perms revoke anim 01234567-9abc-defe-dcba-987654321000",
                "perms autoaccept attach all",
                "perms autoaccept group \"Jane Doe\"",
                "autoreply message Hello, I'm bot. I won't respond to you in next 2 hours",
                "autoreply pause 2h",
                "persist cur cfg",
            ]
        );
        // The setting commands are first, as the example says they should be.
        let (last, settings) = cfg.startup.split_last().unwrap();
        assert!(settings.iter().all(|line| startup::is_setting(&line.request)));
        assert!(!startup::is_setting(&last.request));
        // Nothing in the example is deprecated, with or without the script.
        assert!(cfg.deprecated.is_empty());
        assert_eq!((cfg.persist, cfg.rlv, cfg.autoreply.clone()), (Persist::Off, false, None));
        // The script in a file instead.
        let file = "# startup_file = \"startup.rsl\"";
        assert_eq!(text.matches(&format!("\n{file}\n")).count(), 1, "{file} is not once in the example");
        let cfg = parse(&text.replace(&format!("\n{file}\n"), &format!("\n{}\n", &file[2..]))).unwrap();
        assert_eq!(cfg.startup_file, Some(PathBuf::from("startup.rsl")));
        assert_eq!(
            rejected(&enabled.replace(file, &file[2..])),
            "`startup` and `startup_file` are both set; use only one"
        );
    }

    #[test]
    fn the_handler_lines_of_the_example_make_a_handler_that_can_be_enabled() {
        let text = include_str!("../../../russelbot.example.toml");
        // The lines commented out inside the script, without their `# # `.
        let commented = text.lines().filter_map(|line| line.strip_prefix("# # "));
        let lines: Vec<&str> = commented.filter(|line| line.starts_with("handler ")).collect();
        assert_eq!(lines.len(), 42, "{lines:?}");
        let mut config = parse(text).unwrap().config;
        config.startup = startup::parse(&lines.join("\n")).unwrap();
        assert!(config.startup.iter().all(|line| startup::is_setting(&line.request)));
        // Carried out as the head of the script, none of them is refused.
        let handlers = russel_handlers::all(&config);
        let mut bot = russel_core::bot::testing::bot_with(config, handlers);
        assert_eq!(bot.startup_head(std::time::Instant::now()), Ok(()));
        let listed = russel_core::bot::testing::ok(&mut bot, "handler\tlist");
        assert_eq!(
            listed,
            "greet\tim:avatar\tenabled\ngreet:pause\tsent:im\tenabled\ncount\tim:avatar\tenabled\n\
             tally\tmoney:received\tenabled\nfetch\tim:avatar\tenabled\nradio\tim:avatar\tenabled\nrelay\tim:avatar\tenabled\nclub\trequest:group\tenabled\n\
             welcome\tim:avatar\tenabled"
        );
        // The counter has its value from the start, as `enable` asks.
        assert_eq!(
            russel_core::bot::testing::ok(&mut bot, "handler\tcount\tparam\tn\tshow"),
            "n\tint\t0"
        );
        assert_eq!(
            russel_core::bot::testing::ok(&mut bot, "handler\ttally\tparam\ttotal\tshow"),
            "total\tint\t0"
        );
        // The greeting is kept as it is set, and the action reads it as a
        // template.
        assert_eq!(
            russel_core::bot::testing::ok(&mut bot, "handler\twelcome\tparam\tmessage_template\tshow"),
            "message_template\tstring\tHello, ${ev.sender.name}! Jane Doe looks after me."
        );
        let shown = russel_core::bot::testing::ok(&mut bot, "handler\twelcome\tshow");
        assert!(shown.contains("im $ev.sender $$params.message_template"), "{shown}");
    }

    #[test]
    fn the_variables_of_the_startup_script_are_made_before_the_first_login() {
        // Scenario "Lists from the start" of "Setting commands run before
        // the first login", up to the login.
        let head = |lines: &str| {
            let mut config = parse(&base()).unwrap().config;
            config.startup = startup::parse(lines).unwrap();
            assert!(config.startup.iter().all(|line| startup::is_setting(&line.request)));
            let handlers = russel_handlers::all(&config);
            let mut bot = russel_core::bot::testing::bot_with(config, handlers);
            let outcome = bot.startup_head(std::time::Instant::now());
            (bot, outcome)
        };
        let (mut bot, outcome) = head(
            "handler tp event request:tp\nhandler tp param trusted type set<Avatar>\n\
             handler tp param trusted add \"Jane Doe\"\nhandler tp filter add $ev.sender in $params.trusted\n\
             handler tp action accept $ev\nhandler tp enable\n",
        );
        assert_eq!(outcome, Ok(()));
        let ok = russel_core::bot::testing::ok;
        assert_eq!(ok(&mut bot, "handler\ttp\tparam"), "trusted\tset<Avatar>\t1");
        assert_eq!(
            ok(&mut bot, "handler\ttp\tparam\ttrusted\tshow"),
            "trusted\tset<Avatar>\t1\njane doe"
        );
        assert_eq!(ok(&mut bot, "handler\tlist"), "tp\trequest:tp\tenabled");
        // Scenario "A value that does not read": a config error that names
        // the line of `add`.
        let (_, outcome) = head("global harmless type set<RequestKind>\nglobal harmless add dance\n");
        let error = outcome.unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.reason.contains("`RequestKind`"), "{}", error.reason);
    }

    fn perms_of(tables: &str) -> Rules {
        parse(&format!("{}{tables}", base())).unwrap().perms.clone()
    }

    fn entry(text: &str) -> Entry {
        Entry::parse(text).unwrap()
    }

    #[test]
    fn without_a_perms_table_nothing_is_auto_accepted() {
        assert_eq!(perms_of(""), Rules::default());
        assert_eq!(perms_of("[perms]\n"), Rules::default());
        assert_eq!(perms_of("[perms.autoaccept]\n[perms.except]\n"), Rules::default());
    }

    #[test]
    fn perms_tables_give_the_rules_and_the_exceptions() {
        let rules = perms_of(&format!(
            "[perms.autoaccept]\ntp = [\"Avatar1\", \"Avatar2\"]\n\
             inventory = [\"Owner Resident\", \"{OBJECT}\"]\n"
        ));
        assert_eq!(*rules.rule(Kind::Tp), Rule::List(vec![entry("Avatar1"), entry("Avatar2")]));
        assert_eq!(
            *rules.rule(Kind::Inventory),
            Rule::List(vec![entry("Owner Resident"), entry(OBJECT)])
        );
        for kind in [Kind::Anim, Kind::Attach, Kind::Controls, Kind::Camera] {
            assert_eq!(*rules.rule(kind), Rule::List(vec![]), "{kind}");
        }

        // Everyone, with an exception.
        let rules = perms_of(&format!(
            "[perms.autoaccept]\nanim = \"all\"\n[perms.except]\nanim = [\"{OBJECT}\"]\n"
        ));
        assert_eq!(*rules.rule(Kind::Anim), Rule::All);
        assert_eq!(rules.exceptions(Kind::Anim), [entry(OBJECT)]);

        // Booleans are other spellings of "all" and of an empty list.
        let rules = perms_of("[perms.autoaccept]\nattach = true\ncontrols = false\ncamera = []\n");
        assert_eq!(*rules.rule(Kind::Attach), Rule::All);
        assert_eq!(*rules.rule(Kind::Controls), Rule::List(vec![]));
        assert_eq!(*rules.rule(Kind::Camera), Rule::List(vec![]));

        // Exceptions alone, and an entry written twice.
        let rules = perms_of("[perms.except]\ntp = [\"Jane Doe\", \"jane.doe\", \"John Roe\"]\n");
        assert_eq!(*rules.rule(Kind::Tp), Rule::List(vec![]));
        assert_eq!(rules.exceptions(Kind::Tp), [entry("Jane Doe"), entry("John Roe")]);

        // An exception to a list is fine as long as it is another entry.
        let rules = perms_of(&format!(
            "[perms.autoaccept]\nanim = [\"Jane Doe\"]\n[perms.except]\nanim = [\"{OBJECT}\"]\n"
        ));
        assert_eq!(*rules.rule(Kind::Anim), Rule::List(vec![entry("Jane Doe")]));
        assert_eq!(rules.exceptions(Kind::Anim), [entry(OBJECT)]);
    }

    #[test]
    fn a_malformed_perms_table_is_rejected_with_its_key() {
        let rejected = |tables: &str| rejected(&format!("{}{tables}", base()));
        assert!(rejected("perms = true\n").contains("`perms` must be a table"));
        assert!(rejected("[perms]\nautoaccept = \"all\"\n").contains("`perms.autoaccept` must be a table"));
        assert!(rejected("[perms.accept]\ntp = \"all\"\n").contains("`perms` has no key `accept`"));
        let unknown = rejected("[perms.autoaccept]\nmoney = \"all\"\n");
        assert!(unknown.contains("`perms.autoaccept.money` is no kind of request"), "{unknown}");
        assert!(
            unknown.contains("`tp`, `inventory`, `anim`, `attach`, `controls`, `camera` and `group`"),
            "{unknown}"
        );
        assert!(rejected("[perms.except]\nmoney = []\n").contains("`perms.except.money` is no kind"));
        // The kinds that came after the startup script took the table's
        // place are set with `perms` commands, not here.
        for newer in ["tprequest", "friend", "experience"] {
            let message = rejected(&format!("[perms.autoaccept]\n{newer} = \"all\"\n"));
            assert!(
                message.contains(&format!("`perms.autoaccept.{newer}` is no kind of request")),
                "{message}"
            );
            assert!(
                message.contains("`camera` and `group`") && !message.contains("`friend`,"),
                "{message}"
            );
            assert!(rejected(&format!("[perms.except]\n{newer} = []\n")).contains(&format!("`perms.except.{newer}`")));
        }

        let malformed = rejected("[perms.autoaccept]\ntp = [\"Jane van Doe\"]\n");
        assert!(malformed.contains("`perms.autoaccept.tp`"), "{malformed}");
        assert!(malformed.contains("\"Jane van Doe\" is neither a UUID nor"), "{malformed}");
        assert!(rejected("[perms.except]\ntp = [\"\"]\n").contains("`perms.except.tp`"));
        assert!(rejected("[perms.autoaccept]\ntp = [7]\n").contains("`perms.autoaccept.tp` must hold"));
        for wrong in ["\"everyone\"", "7", "\"Jane Doe\""] {
            let message = rejected(&format!("[perms.autoaccept]\ntp = {wrong}\n"));
            assert!(
                message.contains("`perms.autoaccept.tp` must be \"all\", true, false or an array"),
                "{message}"
            );
        }

        let inside = rejected("[perms.autoaccept]\nanim = [\"all\"]\n");
        assert!(inside.contains("`perms.autoaccept.anim`"), "{inside}");
        assert!(inside.contains("write `anim = \"all\"`"), "{inside}");
        assert!(rejected("[perms.except]\nanim = [\"all\"]\n").contains("`perms.except.anim` has the entry \"all\""));
        for wrong in ["\"all\"", "true", "false"] {
            let message = rejected(&format!("[perms.except]\nanim = {wrong}\n"));
            assert!(message.contains("`perms.except.anim` must be an array"), "{message}");
        }

        let both = rejected("[perms.autoaccept]\nanim = [\"Jane Doe\"]\n[perms.except]\nanim = [\"jane.doe\"]\n");
        assert!(both.contains("`perms.autoaccept.anim` and `perms.except.anim`"), "{both}");
        assert!(both.contains("\"Jane Doe\""), "{both}");
    }

    fn autoreply_table(lines: &str) -> String {
        base() + "[autoreply]\n" + lines
    }

    #[test]
    fn autoreply_configured() {
        let text = autoreply_table("message = \"Hello, I'm bot. I won't respond to you in next 2 hours\"\npause = \"2h\"\n");
        let autoreply = parse(&text).unwrap().autoreply.clone().unwrap();
        assert_eq!(autoreply.message, "Hello, I'm bot. I won't respond to you in next 2 hours");
        assert_eq!(autoreply.pause, Duration::from_secs(2 * 3600));
    }

    #[test]
    fn autoreply_without_a_pause() {
        let autoreply = parse(&autoreply_table("message = \"Away\"\n")).unwrap().autoreply.clone().unwrap();
        assert_eq!(autoreply.pause, Duration::from_secs(3600));
    }

    #[test]
    fn no_autoreply_table() {
        assert_eq!(parse(&base()).unwrap().autoreply, None);
    }

    #[test]
    fn autoreply_without_a_message() {
        let msg = rejected(&autoreply_table("pause = \"2h\"\n"));
        assert!(msg.contains("`autoreply.message`"), "{msg}");
    }

    #[test]
    fn autoreply_with_a_malformed_pause() {
        for pause in ["\"2 hours\"", "\"30\"", "\"30m2h\"", "\"400d\"", "30"] {
            let msg = rejected(&autoreply_table(&format!("message = \"Away\"\npause = {pause}\n")));
            assert!(msg.contains("`autoreply.pause`") && msg.contains("`1h30m`"), "{msg}");
        }
    }

    #[test]
    fn autoreply_with_a_blank_or_wrong_message() {
        for message in ["\"  \"", "5", &format!("\"{}\"", "x".repeat(1024))] {
            let msg = rejected(&autoreply_table(&format!("message = {message}\n")));
            assert!(msg.contains("`autoreply.message`"), "{msg}");
        }
    }

    #[test]
    fn autoreply_not_a_table_or_with_another_key() {
        let msg = rejected(&(base() + "autoreply = \"Away\"\n"));
        assert!(msg.contains("`autoreply`"), "{msg}");
        let msg = rejected(&autoreply_table("message = \"Away\"\ntext = \"x\"\n"));
        assert!(msg.contains("`autoreply.text`"), "{msg}");
    }

    // ----------------------------- tables of modules that are not built in

    mod modules_left_out {
        use super::*;

        const XMPP: &str = "[xmpp]\ncomponent = \"bot.rig.test\"\nsecret = \"s\"\nowners = [\"me@rig.test\"]\n";
        const WEB: &str = "[web]\nlisten = \"127.0.0.1:8080\"\n";

        #[test]
        fn one_missing_module_is_named_with_both_ways_out() {
            assert_eq!(missing_modules(&[]), None);
            assert_eq!(
                missing_modules(&["xmpp"]).unwrap(),
                "the config has an `[xmpp]` table, but this rslbot is built without the `xmpp` module: \
                 remove the table, or use an rslbot built with `xmpp`"
            );
            let web = missing_modules(&["web"]).unwrap();
            assert!(web.contains("`[web]` table") && web.contains("built with `web`"), "{web}");
        }

        #[test]
        fn two_missing_modules_are_both_named() {
            assert_eq!(
                missing_modules(&["web", "xmpp"]).unwrap(),
                "the config has `[web]` and `[xmpp]` tables, but this rslbot is built without the `web` and `xmpp` modules: \
                 remove the tables, or use an rslbot built with them"
            );
            let words = |given: &[&str]| listed(&given.iter().map(|word| word.to_string()).collect::<Vec<_>>());
            assert_eq!(words(&["a"]), "a");
            assert_eq!(words(&["a", "b"]), "a and b");
            assert_eq!(words(&["a", "b", "c"]), "a, b and c");
        }

        #[test]
        fn a_config_without_the_tables_is_accepted_by_every_build() {
            let cfg = parse(&base()).unwrap();
            assert!(cfg.deprecated.is_empty());
            // The interfaces that may pay are names: they need no module.
            let pays = "[logs]\ntransactions = \"tx.tsv\"\n[payments]\nlimit = 10\nperms = [\"ctl\", \"xmpp\", \"web\"]\n";
            assert!(parse(&(base() + pays)).is_ok());
        }

        #[cfg(not(feature = "xmpp"))]
        #[test]
        fn an_xmpp_table_without_the_gateway_is_refused() {
            let msg = rejected(&(base() + XMPP));
            assert!(msg.contains("`[xmpp]`") && msg.contains("remove the table"), "{msg}");
            assert!(msg.contains("an rslbot built with `xmpp`"), "{msg}");
            // It is a table the program knows, not an unknown key.
            assert!(!msg.contains("unknown"), "{msg}");
            // Whatever the key holds: the table is not looked into.
            for held in ["[xmpp]\nsecret = 5\n", "[xmpp]\nother = 1\n", "xmpp = 5\n", "[xmpp]\n"] {
                let msg = rejected(&(base() + held));
                assert!(msg.contains("built without the `xmpp` module"), "{held}: {msg}");
                assert!(!msg.contains("xmpp.") && !msg.contains("must be"), "{held}: {msg}");
            }
        }

        #[cfg(not(feature = "web"))]
        #[test]
        fn a_web_table_without_the_web_interface_is_refused() {
            let msg = rejected(&(base() + WEB));
            assert!(msg.contains("`[web]`") && msg.contains("remove the table"), "{msg}");
            assert!(msg.contains("an rslbot built with `web`"), "{msg}");
            assert!(!msg.contains("unknown"), "{msg}");
            // Whatever the key holds: the table is not looked into.
            for held in ["[web]\nlisten = 8080\n", "[web]\nuser = \"me\"\n", "web = true\n", "[web]\n"] {
                let msg = rejected(&(base() + held));
                assert!(msg.contains("built without the `web` module"), "{held}: {msg}");
                assert!(!msg.contains("web.listen") && !msg.contains("must be"), "{held}: {msg}");
            }
        }

        #[cfg(not(any(feature = "web", feature = "xmpp")))]
        #[test]
        fn both_tables_without_either_module_are_both_named() {
            let msg = rejected(&(base() + XMPP + WEB));
            assert!(msg.contains("`[web]` and `[xmpp]` tables"), "{msg}");
            assert!(msg.contains("the `web` and `xmpp` modules"), "{msg}");
        }

        #[cfg(all(feature = "web", not(feature = "xmpp")))]
        #[test]
        fn only_the_table_of_the_missing_module_is_named() {
            let msg = rejected(&(base() + XMPP + WEB));
            assert!(msg.contains("`[xmpp]`") && !msg.contains("`[web]`"), "{msg}");
        }

        #[cfg(all(feature = "xmpp", not(feature = "web")))]
        #[test]
        fn only_the_table_of_the_missing_module_is_named() {
            let msg = rejected(&(base() + XMPP + WEB));
            assert!(msg.contains("`[web]`") && !msg.contains("`[xmpp]`"), "{msg}");
        }

        /// What else is wrong with the config does not come first.
        #[cfg(not(all(feature = "web", feature = "xmpp")))]
        #[test]
        fn a_missing_module_is_said_before_anything_else_that_is_wrong() {
            let table = if cfg!(feature = "xmpp") { WEB } else { XMPP };
            let msg = rejected(&format!("user = \"Sit Bot\"\nsit = \"nowhere\"\n{table}"));
            assert!(msg.contains("built without"), "{msg}");
        }

        #[cfg(all(feature = "web", feature = "xmpp"))]
        #[test]
        fn a_build_with_both_modules_reads_both_tables() {
            let cfg = parse(&(base() + XMPP + WEB)).unwrap();
            assert_eq!(cfg.xmpp.as_ref().unwrap().component, "bot.rig.test");
            assert_eq!(cfg.web.as_ref().unwrap().listen, "127.0.0.1:8080".parse().unwrap());
            // And checks them, as before.
            let msg = rejected(&(base() + "[web]\nlisten = 8080\n"));
            assert!(msg.contains("`web.listen`"), "{msg}");
        }
    }

    // ------------------------------------------------ the `[xmpp]` table

    #[cfg(feature = "xmpp")]
    mod xmpp_table {
        use super::*;

        fn xmpp_table(lines: &str) -> String {
            base() + "[xmpp]\n" + lines
        }

        const XMPP_MINIMAL: &str = "component = \"Russel.SL.example.org\"\nsecret = \"s3cret\"\nowners = [\"me@example.org\"]\n";

        #[test]
        fn xmpp_gateway_configured() {
            let xmpp = parse(&xmpp_table(XMPP_MINIMAL)).unwrap().xmpp.unwrap();
            assert_eq!(xmpp.component, "russel.sl.example.org");
            assert_eq!(xmpp.server, "127.0.0.1:5347");
            assert_eq!(xmpp.secret.expose(), "s3cret");
            assert_eq!(xmpp.owners, ["me@example.org"]);
        }

        #[test]
        fn xmpp_server_port_given() {
            for server in ["localhost:5348", "127.0.0.2:5348", "[::1]:5348", "LOCALHOST:5348"] {
                let text = xmpp_table(&format!("{XMPP_MINIMAL}server = \"{server}\"\n"));
                assert_eq!(parse(&text).unwrap().xmpp.unwrap().server, server);
            }
        }

        #[test]
        fn xmpp_not_mentioned() {
            assert_eq!(parse(&base()).unwrap().xmpp, None);
        }

        #[test]
        fn xmpp_owners_count_once_in_lower_case() {
            let text = xmpp_table(
                "component = \"bot.rig.test\"\nsecret = \"x\"\nowners = [\"Me@Example.org\", \"me@example.org\", \"you@rig.test\"]\n",
            );
            assert_eq!(parse(&text).unwrap().xmpp.unwrap().owners, ["me@example.org", "you@rig.test"]);
        }

        #[test]
        fn xmpp_table_without_owners() {
            for owners in ["", "owners = []\n", "owners = \"me@example.org\"\n", "owners = [1]\n"] {
                let msg = rejected(&xmpp_table(&format!("component = \"bot.rig.test\"\nsecret = \"x\"\n{owners}")));
                assert!(msg.contains("`xmpp.owners`"), "{msg}");
            }
        }

        #[test]
        fn xmpp_owner_with_a_resource() {
            for owner in ["me@example.org/phone", "example.org", "@example.org", "me@", "me@exa mple.org"] {
                let msg = rejected(&xmpp_table(&format!(
                    "component = \"bot.rig.test\"\nsecret = \"x\"\nowners = [\"{owner}\"]\n"
                )));
                assert!(
                    msg.contains("`xmpp.owners`") && msg.contains(owner) && msg.contains("`user@domain`"),
                    "{msg}"
                );
            }
        }

        #[test]
        fn xmpp_component_that_is_an_account() {
            for component in ["bot@example.org", "example.org/res", "", "bad..domain", "-x.org", "a b.org"] {
                let msg = rejected(&xmpp_table(&format!(
                    "component = \"{component}\"\nsecret = \"x\"\nowners = [\"me@example.org\"]\n"
                )));
                assert!(msg.contains("`xmpp.component`"), "{msg}");
            }
            let msg = rejected(&xmpp_table("component = 5\nsecret = \"x\"\nowners = [\"me@example.org\"]\n"));
            assert!(msg.contains("`xmpp.component`"), "{msg}");
            let msg = rejected(&xmpp_table("secret = \"x\"\nowners = [\"me@example.org\"]\n"));
            assert!(msg.contains("`xmpp.component`"), "{msg}");
        }

        #[test]
        fn xmpp_server_on_another_host() {
            for server in ["xmpp.example.org:5347", "192.0.2.10:5347", "[2001:db8::1]:5347", "0.0.0.0:5347"] {
                let msg = rejected(&xmpp_table(&format!("{XMPP_MINIMAL}server = \"{server}\"\n")));
                assert!(
                    msg.contains("`xmpp.server`") && msg.contains("not encrypted") && msg.contains("this host"),
                    "{msg}"
                );
            }
            for server in ["localhost", "localhost:0", "localhost:65536", "localhost:x", "[::1]"] {
                let msg = rejected(&xmpp_table(&format!("{XMPP_MINIMAL}server = \"{server}\"\n")));
                assert!(msg.contains("`xmpp.server`"), "{msg}");
            }
            let msg = rejected(&xmpp_table(&format!("{XMPP_MINIMAL}server = 5347\n")));
            assert!(msg.contains("`xmpp.server`"), "{msg}");
        }

        #[test]
        fn xmpp_secret_must_be_given() {
            for secret in ["", "secret = \"\"\n", "secret = 1\n"] {
                let msg = rejected(&xmpp_table(&format!(
                    "component = \"bot.rig.test\"\n{secret}owners = [\"me@example.org\"]\n"
                )));
                assert!(msg.contains("`xmpp.secret`"), "{msg}");
            }
        }

        #[test]
        fn unknown_key_in_the_xmpp_table() {
            let msg = rejected(&xmpp_table(&format!("{XMPP_MINIMAL}password = \"x\"\n")));
            assert!(msg.contains("`xmpp.password`"), "{msg}");
            for key in ["`component`", "`server`", "`secret`", "`owners`"] {
                assert!(msg.contains(key), "{msg}");
            }
            let msg = rejected(&(base() + "xmpp = \"bot.rig.test\"\n"));
            assert!(msg.contains("`xmpp`"), "{msg}");
        }

        #[test]
        fn the_xmpp_secret_stays_out_of_debug_output_and_errors() {
            let secret = "Very-Secret-42";
            let cfg = parse(&xmpp_table(&format!(
                "component = \"bot.rig.test\"\nsecret = \"{secret}\"\nowners = [\"me@example.org\"]\n"
            )))
            .unwrap();
            let shown = format!("{cfg:?} {:?} {:#?}", cfg.xmpp, cfg);
            assert!(!shown.contains(secret), "{shown}");
            assert!(shown.contains("***"));
            for broken in [
                format!("component = \"bot@rig.test\"\nsecret = \"{secret}\"\nowners = [\"me@example.org\"]\n"),
                format!("component = \"bot.rig.test\"\nsecret = \"{secret}\"\nowners = [\"me\"]\n"),
                format!("component = \"bot.rig.test\"\nsecret = \"{secret}\"\nserver = \"10.0.0.1:1\"\nowners = [\"me@x.org\"]\n"),
                format!("component = \"bot.rig.test\"\nsecret = \"{secret}\"\nowners = [\"me@x.org\"]\nother = 1\n"),
            ] {
                let msg = rejected(&xmpp_table(&broken));
                assert!(!msg.contains(secret), "{msg}");
            }
        }

        #[test]
        fn example_file_is_valid_with_its_xmpp_table_enabled() {
            let text = include_str!("../../../russelbot.example.toml");
            let mut enabled = text.to_string();
            for line in [
                "# [xmpp]",
                "# component = \"russel.sl.example.org\"",
                "# server = \"127.0.0.1:5347\"",
                "# secret = \"the component_secret of the server\"",
                "# owners = [\"me@example.org\"]",
            ] {
                assert_eq!(text.matches(&format!("\n{line}\n")).count(), 1, "{line} is not once in the example");
                enabled = enabled.replace(&format!("\n{line}\n"), &format!("\n{}\n", &line[2..]));
            }
            let xmpp = parse(&enabled).unwrap().xmpp.unwrap();
            assert_eq!(xmpp.component, "russel.sl.example.org");
            assert_eq!(xmpp.server, "127.0.0.1:5347");
            assert_eq!(xmpp.owners, ["me@example.org"]);
        }
    }

    // ------------------------------------------------- the `[web]` table

    #[cfg(feature = "web")]
    mod web_table {
        use super::*;

        fn web_table(lines: &str) -> String {
            base() + "[web]\n" + lines
        }

        #[test]
        fn web_interface_configured() {
            let web = parse(&web_table("listen = \"127.0.0.1:8080\"\n")).unwrap().web.unwrap();
            assert_eq!(web.listen, "127.0.0.1:8080".parse().unwrap());
            assert_eq!(web.password, None);
            let web = parse(&web_table("listen = \"127.0.0.1:8080\"\npassword = \"s3cret\"\n"))
                .unwrap()
                .web
                .unwrap();
            assert_eq!(web.password.unwrap().expose(), "s3cret");
            for (given, address) in [
                ("localhost:8080", "127.0.0.1:8080"),
                ("LocalHost:1", "127.0.0.1:1"),
                ("0.0.0.0:65535", "0.0.0.0:65535"),
                ("[::1]:8080", "[::1]:8080"),
                ("[::]:8080", "[::]:8080"),
                ("192.168.1.5:8080", "192.168.1.5:8080"),
            ] {
                let web = parse(&web_table(&format!("listen = \"{given}\"\n"))).unwrap().web.unwrap();
                assert_eq!(web.listen, address.parse().unwrap(), "{given}");
            }
        }

        #[test]
        fn web_not_mentioned() {
            assert_eq!(parse(&base()).unwrap().web, None);
        }

        #[test]
        fn web_table_without_listen() {
            for table in ["password = \"s3cret\"\n", ""] {
                let msg = rejected(&web_table(table));
                assert!(msg.contains("`web.listen`"), "{msg}");
            }
        }

        #[test]
        fn malformed_listen() {
            for listen in [
                "\"8080\"",
                "\"127.0.0.1\"",
                "\"127.0.0.1:0\"",
                "\"127.0.0.1:70000\"",
                "\"127.0.0.1:x\"",
                "8080",
            ] {
                let msg = rejected(&web_table(&format!("listen = {listen}\n")));
                assert!(msg.contains("`web.listen`") && msg.contains("`host:port`"), "{listen}: {msg}");
            }
        }

        #[test]
        fn listen_on_a_host_name() {
            for listen in ["bot.example.org:8080", "::1:8080", "[localhost]:8080", ":8080"] {
                let msg = rejected(&web_table(&format!("listen = \"{listen}\"\n")));
                assert!(
                    msg.contains("`web.listen`") && msg.contains("`localhost`") && msg.contains("IP address"),
                    "{listen}: {msg}"
                );
            }
        }

        #[test]
        fn unknown_key_in_the_web_table() {
            let msg = rejected(&web_table("listen = \"127.0.0.1:8080\"\nuser = \"me\"\n"));
            assert!(
                msg.contains("`web.user`") && msg.contains("`listen`") && msg.contains("`password`"),
                "{msg}"
            );
            let msg = rejected(&(base() + "web = \"127.0.0.1:8080\"\n"));
            assert!(msg.contains("`web`"), "{msg}");
        }

        #[test]
        fn empty_web_password() {
            for password in ["\"\"", "1234"] {
                let msg = rejected(&web_table(&format!("listen = \"127.0.0.1:8080\"\npassword = {password}\n")));
                assert!(msg.contains("`web.password`"), "{msg}");
            }
        }

        #[test]
        fn the_web_password_stays_out_of_debug_output_and_errors() {
            let password = "Very-Secret-43";
            let cfg = parse(&web_table(&format!("listen = \"127.0.0.1:8080\"\npassword = \"{password}\"\n"))).unwrap();
            let shown = format!("{cfg:?} {:?} {:#?}", cfg.web, cfg);
            assert!(!shown.contains(password), "{shown}");
            assert!(shown.contains("***"));
            for broken in [
                format!("listen = \"bot.example.org:8080\"\npassword = \"{password}\"\n"),
                format!("password = \"{password}\"\n"),
                format!("listen = \"127.0.0.1:8080\"\npassword = \"{password}\"\nother = 1\n"),
            ] {
                let msg = rejected(&web_table(&broken));
                assert!(!msg.contains(password), "{msg}");
            }
        }

        #[test]
        fn example_file_is_valid_with_its_web_table_enabled() {
            let text = include_str!("../../../russelbot.example.toml");
            let mut enabled = text.to_string();
            for line in ["# [web]", "# listen = \"127.0.0.1:8080\"", "# password = \"choose one\""] {
                assert_eq!(text.matches(&format!("\n{line}\n")).count(), 1, "{line} is not once in the example");
                enabled = enabled.replace(&format!("\n{line}\n"), &format!("\n{}\n", &line[2..]));
            }
            let web = parse(&enabled).unwrap().web.unwrap();
            assert_eq!(web.listen, "127.0.0.1:8080".parse().unwrap());
            assert_eq!(web.password.unwrap().expose(), "choose one");
        }
    }

    #[test]
    fn example_file_is_valid_with_its_optional_keys_enabled() {
        let text = include_str!("../../../russelbot.example.toml");
        let commented = "# fetch_offline_im = ";
        assert!(text.contains(commented), "fetch_offline_im is not in the example");
        let enabled = text.replace(commented, "fetch_offline_im = ");
        let cfg = parse(&enabled).unwrap();
        assert!(cfg.fetch_offline_im);
    }

    /// The example with the block from `# [table]` to the next blank line
    /// uncommented, for each table named.
    fn with_tables(text: &str, tables: &[&str]) -> String {
        let mut enabled = text.to_string();
        for table in tables {
            let head = format!("\n# [{table}]\n");
            let start = enabled.find(&head).unwrap_or_else(|| panic!("[{table}] is not in the example")) + 1;
            let end = enabled[start..].find("\n\n").map_or(enabled.len(), |at| start + at);
            let block: Vec<&str> = enabled[start..end]
                .lines()
                .map(|line| line.strip_prefix("# ").unwrap_or(line))
                .collect();
            enabled = format!("{}{}{}", &enabled[..start], block.join("\n"), &enabled[end..]);
        }
        enabled
    }

    #[test]
    fn example_file_is_valid_with_its_logs_and_payments_tables() {
        let text = include_str!("../../../russelbot.example.toml");
        let cfg = parse(&with_tables(text, &["logs", "payments"])).unwrap();
        assert_eq!(
            cfg.logs,
            LogPaths {
                chat: log("chat.tsv", "logs.chat"),
                im: log("im.tsv", "logs.im"),
                group: log("group.tsv", "logs.group"),
                transactions: log("transactions.tsv", "logs.transactions"),
            }
        );
        let payments = cfg.payments.clone().unwrap();
        assert_eq!(payments.limit, Some(1000));
        assert_eq!(payments.renew, Some(Duration::from_secs(7 * 86_400)));
        assert_eq!(payments.perms, [true, false, true, false]);
        assert_eq!(payments.whitelist.map(|list| list.len()), Some(2));
        assert_eq!(payments.blacklist, [entry("John Roe")]);
        assert_eq!(payments.unlimited, [entry("Owner Resident")]);
        assert!(cfg.deprecated.is_empty());
        // The payments table alone needs the transactions file.
        assert!(rejected(&with_tables(text, &["payments"])).contains("`payments.limit`"));
        // All the tables at once, of the modules the program is built
        // with.
        let mut all = vec!["logs", "payments"];
        all.extend(["xmpp"].iter().filter(|_| cfg!(feature = "xmpp")));
        all.extend(["web"].iter().filter(|_| cfg!(feature = "web")));
        assert!(parse(&with_tables(text, &all)).is_ok());
    }

    // ------------------------------------------------- startup script

    fn script_texts(cfg: &Config) -> Vec<(usize, &str)> {
        cfg.startup.iter().map(|line| (line.number, line.text.as_str())).collect()
    }

    #[test]
    fn startup_is_a_script_of_command_lines() {
        let cfg = parse(&format!(
            "{}startup = '''\n# settings\nrlv mode on\nperms autoaccept tp \"Jane Doe\"\n\npersist cur cfg\n'''\n",
            base()
        ))
        .unwrap();
        assert_eq!(
            script_texts(&cfg),
            [(2, "rlv mode on"), (3, "perms autoaccept tp \"Jane Doe\""), (5, "persist cur cfg")]
        );
        assert_eq!((cfg.startup_key(), &cfg.startup_file), ("startup", &None));
        assert!(cfg.deprecated.is_empty());
        // Without the keys there is no script, and an empty one is none.
        assert!(parse(&base()).unwrap().startup.is_empty());
        assert!(parse(&format!("{}startup = \"\"\n", base())).unwrap().startup.is_empty());
    }

    #[test]
    fn startup_and_startup_file_exclude_each_other() {
        let msg = rejected(&format!("{}startup = \"rlv mode on\"\nstartup_file = \"startup.rsl\"\n", base()));
        assert!(msg.contains("`startup`") && msg.contains("`startup_file`"), "{msg}");
    }

    #[test]
    fn startup_keys_of_the_wrong_type_are_rejected() {
        let msg = rejected(&format!("{}startup = [\"rlv mode on\"]\n", base()));
        assert!(msg.contains("`startup` must be a string"), "{msg}");
        for bad in ["\"\"", "true", "[\"startup.rsl\"]"] {
            let msg = rejected(&format!("{}startup_file = {bad}\n", base()));
            assert!(msg.contains("`startup_file` must be a non-empty file path"), "{bad}: {msg}");
        }
    }

    #[test]
    fn a_script_that_is_not_in_its_form_is_rejected_with_its_line() {
        let with = |script: &str| rejected(&format!("{}startup = '''\n{script}'''\n", base()));
        let msg = with("rlv mode on\nsay hi\nteleport 128 128 25\n");
        assert!(msg.contains("`startup`: line 3: unknown command `teleport`"), "{msg}");
        let msg = with("sit\n");
        assert!(msg.contains("`startup`: line 1: `sit` takes 1 argument"), "{msg}");
        let msg = with("\nrlv mode loud\n");
        assert!(msg.contains("`startup`: line 2: `rlv mode` takes"), "{msg}");
        let msg = with("say one\nim \"Jane Doe hi\nsay two\n");
        assert!(msg.contains("`startup`: line 2:") && msg.contains("quote"), "{msg}");
        let msg = with("help\n");
        assert!(msg.contains("line 1: unknown command `help`"), "{msg}");
        // What only the bot can judge is not judged here.
        assert!(parse(&format!("{}startup = \"sit chair\\nautoreply pause soon\"\n", base())).is_ok());
    }

    /// A config file and, beside it, the file its `startup_file` names.
    struct Files {
        dir: PathBuf,
    }

    impl Files {
        fn new(name: &str) -> Files {
            let dir = std::env::temp_dir().join(format!("russelbot-config-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Files { dir }
        }

        fn script(&self) -> PathBuf {
            self.dir.join("startup.rsl")
        }

        /// Loads `base()` with `startup_file` naming the script file.
        fn load(&self) -> Result<Loaded, ConfigError> {
            let config = self.dir.join("russelbot.toml");
            std::fs::write(&config, format!("{}startup_file = '{}'\n", base(), self.script().display())).unwrap();
            load(&config)
        }
    }

    impl Drop for Files {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn a_script_file_holds_what_startup_would() {
        const SCRIPT: &str = "# settings\nrlv mode on\n\npersist\n";
        let files = Files::new("file");
        std::fs::write(files.script(), SCRIPT).unwrap();
        let from_file = files.load().unwrap();
        let inline = parse(&format!("{}startup = '''{SCRIPT}'''\n", base())).unwrap();
        assert_eq!(script_texts(&from_file), [(2, "rlv mode on"), (4, "persist")]);
        assert_eq!(from_file.startup_key(), "startup_file");
        // Apart from where the script is, the two configs are the same.
        assert_eq!(
            Config {
                startup_file: None,
                ..from_file.config
            },
            inline.config
        );
    }

    #[test]
    fn a_ding_in_the_startup_script_is_judged_by_its_form() {
        let with = |line: &str| parse(&format!("{}startup = \"{line}\"\n", base()));
        let msg = with("ding bell.ogg phone").unwrap_err().0;
        assert!(msg.contains("line 1") && msg.contains("`phone`"), "{msg}");
        assert!(with("ding bell.ogg").unwrap_err().0.contains("`ding FILE SINK [SINK...]`"));
        // Whether the file is there, and the sinks can be played on, is
        // for the bot to judge when it is carried out.
        assert!(with("ding nope.ogg local web").is_ok());
    }

    #[test]
    fn sounds_dir_is_optional_and_a_path() {
        assert_eq!(parse(&base()).unwrap().sounds_dir, None);
        let given = |value: &str| parse(&format!("{}sounds_dir = {value}\n", base()));
        let cfg = given("\"/usr/share/sounds/oxygen/stereo\"").unwrap();
        assert_eq!(cfg.sounds_dir, Some(PathBuf::from("/usr/share/sounds/oxygen/stereo")));
        // A relative path stays relative: it is taken from where the bot
        // was started.
        assert_eq!(given("\"sounds\"").unwrap().sounds_dir, Some(PathBuf::from("sounds")));
        for bad in ["5", "\"\"", "true", "[\"sounds\"]", "{ dir = \"sounds\" }"] {
            let msg = given(bad).unwrap_err().0;
            assert!(msg.contains("`sounds_dir`"), "{bad}: {msg}");
        }
    }

    #[test]
    fn example_file_is_valid_with_its_sounds_dir_enabled() {
        let text = include_str!("../../../russelbot.example.toml");
        let line = "# sounds_dir = \"/usr/share/sounds/oxygen/stereo\"";
        assert_eq!(text.matches(&format!("\n{line}\n")).count(), 1, "{line} is not once in the example");
        let enabled = text.replace(line, &line[2..]);
        let cfg = parse(&enabled).unwrap();
        assert_eq!(cfg.sounds_dir, Some(PathBuf::from("/usr/share/sounds/oxygen/stereo")));
        assert_eq!(parse(text).unwrap().sounds_dir, None);
    }

    #[test]
    fn sounds_dir_must_be_a_directory_when_the_config_is_loaded() {
        let files = Files::new("sounds");
        let config = files.dir.join("russelbot.toml");
        let load_with = |dir: &Path| {
            std::fs::write(&config, format!("{}sounds_dir = '{}'\n", base(), dir.display())).unwrap();
            load(&config)
        };
        // An empty directory is one: its files are looked at by `ding`.
        let sounds = files.dir.join("sounds");
        std::fs::create_dir(&sounds).unwrap();
        assert_eq!(load_with(&sounds).unwrap().sounds_dir.as_deref(), Some(sounds.as_path()));
        let missing = files.dir.join("nope");
        let msg = load_with(&missing).unwrap_err().0;
        assert!(msg.contains("`sounds_dir`") && msg.contains("nope"), "{msg}");
        let bell = sounds.join("bell.ogg");
        std::fs::write(&bell, b"OggS").unwrap();
        let msg = load_with(&bell).unwrap_err().0;
        assert!(msg.contains("`sounds_dir`") && msg.contains("is not a directory"), "{msg}");
    }

    #[test]
    fn a_script_file_that_cannot_be_read_is_rejected() {
        let files = Files::new("missing");
        let msg = files.load().unwrap_err().0;
        assert!(msg.contains("russelbot.toml: `startup_file`: cannot read"), "{msg}");
        assert!(msg.contains("startup.rsl"), "{msg}");
        // Neither can one that is not text.
        std::fs::write(files.script(), [b's', b'a', b'y', b' ', 0xff, 0xfe]).unwrap();
        let msg = files.load().unwrap_err().0;
        assert!(msg.contains("`startup_file`: cannot read") && msg.contains("UTF-8"), "{msg}");
    }

    #[test]
    fn a_script_file_that_is_not_in_its_form_is_rejected_with_its_line() {
        let files = Files::new("form");
        std::fs::write(files.script(), "say one\nim \"Jane Doe hi\n").unwrap();
        let msg = files.load().unwrap_err().0;
        assert!(msg.contains("`startup_file`: line 2:") && msg.contains("quote"), "{msg}");
    }

    // --------------------------------------------------- deprecations

    fn notes(more: &str) -> Vec<String> {
        parse(&format!("{}{more}", base())).unwrap().deprecated
    }

    #[test]
    fn a_config_without_deprecated_keys_has_no_notes() {
        assert_eq!(notes(""), Vec::<String>::new());
        assert_eq!(notes("socket = true\nstartup = \"rlv mode on\"\n"), Vec::<String>::new());
        #[cfg(feature = "xmpp")]
        assert_eq!(
            notes("[xmpp]\ncomponent = \"a.b\"\nsecret = \"s\"\nowners = [\"me@b\"]\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn deprecated_persist_is_named_with_the_persist_command() {
        let said = notes("persist = [\"cfg\", \"cur\"]\n");
        assert_eq!(said.len(), 1);
        assert!(said[0].starts_with("`persist` is deprecated; "), "{}", said[0]);
        assert!(said[0].contains("`persist cfg cur`") && said[0].contains("startup"), "{}", said[0]);
        assert!(notes("persist = \"cur\"\n")[0].contains("`persist cur cur`"));
        assert!(notes("persist = \"cfg\"\n")[0].contains("`persist cfg cfg`"));
        assert!(notes("[persist]\nsit = \"cfg\"\n")[0].contains("`persist cur cfg`"));
        assert!(notes("[persist]\natstart = true\n")[0].contains("`persist cur cur`"));
    }

    #[test]
    fn a_persist_that_holds_nothing_can_be_left_out() {
        for off in [
            "persist = \"off\"\n",
            "persist = false\n",
            "[persist]\n",
            "[persist]\natstart = false\n",
        ] {
            let said = notes(off);
            assert_eq!(said.len(), 1, "{off}");
            assert!(
                said[0].contains("leave it out") && !said[0].contains("`persist "),
                "{off}: {}",
                said[0]
            );
        }
    }

    #[test]
    fn the_persist_tables_rlv_keys_are_named_with_their_commands() {
        let said = notes("[persist]\noverride = [\"sit\", \"tp\"]\nrlv = \"follow\"\n");
        assert_eq!(said.len(), 1);
        assert!(said[0].contains("`rlv persist follow`"), "{}", said[0]);
        assert!(said[0].contains("`rlv persist override sit tp`"), "{}", said[0]);
        assert!(!said[0].contains("`persist c"), "{}", said[0]);
        let said = notes("[persist]\nposition = \"cfg\"\nrlv = \"drop\"\noverride = []\n");
        assert!(said[0].contains("`rlv persist drop`"), "{}", said[0]);
        assert!(said[0].contains("`rlv persist override none`"), "{}", said[0]);
        // The setting commands come first.
        let (settings, persist) = (said[0].find("`rlv persist").unwrap(), said[0].find("`persist cfg cur`").unwrap());
        assert!(settings < persist, "{}", said[0]);
        // Every command named is one the script takes.
        for command in [
            "rlv persist follow",
            "rlv persist override sit tp",
            "rlv persist override none",
            "persist cfg cur",
        ] {
            assert!(startup::parse(command).is_ok(), "{command}");
        }
    }

    #[test]
    fn deprecated_rlv_is_named_with_rlv_mode_on() {
        assert_eq!(
            notes("rlv = true\n"),
            ["`rlv` is deprecated; write the startup script command `rlv mode on` instead (see `startup`)"]
        );
        let said = notes("rlv = false\n");
        assert!(
            said[0].starts_with("`rlv` is deprecated") && said[0].contains("leave it out"),
            "{}",
            said[0]
        );
    }

    #[test]
    fn deprecated_perms_are_named_with_the_perms_commands() {
        let said = notes(
            "[perms.autoaccept]\ntp = [\"Jane Doe\", \"sitbot\"]\nanim = \"all\"\nattach = true\ncontrols = false\n\
             [perms.except]\nanim = [\"01234567-9abc-defe-dcba-987654321000\", \"John Roe\"]\n",
        );
        assert_eq!(said.len(), 1);
        let said = &said[0];
        assert!(said.starts_with("`perms` is deprecated; "), "{said}");
        for command in [
            "perms autoaccept tp \"Jane Doe\" sitbot",
            "perms autoaccept anim all",
            "perms revoke anim 01234567-9abc-defe-dcba-987654321000 \"John Roe\"",
            "perms autoaccept attach all",
        ] {
            assert!(said.contains(&format!("`{command}`")), "{command}: {said}");
            assert!(startup::parse(command).is_ok(), "{command}");
        }
        assert!(!said.contains("controls") && !said.contains("cannot be written"), "{said}");
        // The exceptions come after the rule they are exceptions of.
        assert!(
            said.find("autoaccept anim all").unwrap() < said.find("revoke anim").unwrap(),
            "{said}"
        );
    }

    #[test]
    fn an_exception_under_a_list_rule_is_named_as_having_no_command() {
        let said = notes(
            "[perms.autoaccept]\nanim = [\"Jane Doe\"]\n[perms.except]\nanim = [\"01234567-9abc-defe-dcba-987654321000\"]\n\
             tp = [\"John Roe\"]\n",
        );
        assert!(said[0].contains("`perms autoaccept anim \"Jane Doe\"`"), "{}", said[0]);
        assert!(
            said[0].contains("the exceptions for `tp`, `anim` cannot be written in the startup script"),
            "{}",
            said[0]
        );
        assert!(!said[0].replace("`perms revoke` makes", "").contains("perms revoke"), "{}", said[0]);
    }

    #[test]
    fn deprecated_autoreply_is_named_with_the_autoreply_commands() {
        let said = notes("[autoreply]\nmessage = \"Away\"\npause = \"2h\"\n");
        assert_eq!(said.len(), 1);
        assert!(said[0].starts_with("`autoreply` is deprecated; "), "{}", said[0]);
        assert!(
            said[0].contains("`autoreply message Away`") && said[0].contains("`autoreply pause 2h`"),
            "{}",
            said[0]
        );
        // Without a pause there is only the text, in quotes when it needs them.
        let said = notes("[autoreply]\nmessage = \"I am \\\"a bot\\\".  Away\"\n");
        assert!(!said[0].contains("autoreply pause"), "{}", said[0]);
        let command = "autoreply message \"I am \\\"a bot\\\".  Away\"";
        assert!(said[0].contains(&format!("`{command}`")), "{}", said[0]);
        let script = startup::parse(command).unwrap();
        assert_eq!(
            script[0].request,
            russel_core::control::Request::Autoreply(russel_core::control::AutoreplyRequest::Message("I am \"a bot\".  Away".to_string()))
        );
    }

    #[test]
    fn every_deprecated_key_has_its_own_note() {
        let said = notes("persist = \"cfg\"\nrlv = true\n[perms.autoaccept]\ntp = \"all\"\n[autoreply]\nmessage = \"Away\"\n").join("\n");
        for key in ["`persist` is", "`rlv` is", "`perms` is", "`autoreply` is"] {
            assert_eq!(said.matches(key).count(), 1, "{key}: {said}");
        }
        let old = parse(&format!("{}rlv = true\n", base()).replace("sit = ", "object = ")).unwrap();
        assert_eq!(old.deprecated.len(), 2);
        assert!(old.deprecated[0].starts_with("`object`") && old.deprecated[1].starts_with("`rlv`"));
    }

    // ------------------------------------- the settings tests are made of

    /// The tests of the bot make their settings by hand, with
    /// `config::testing`: each of those is what a config file gives.
    #[test]
    fn the_settings_tests_build_are_what_a_file_gives() {
        use russel_core::config::testing as built;
        const ACCOUNT: &str = "user = \"Sit Bot\"\npassword = \"secret\"\n";
        let given = |more: &str| parse(&format!("{ACCOUNT}{more}")).unwrap().config;
        let place = format!("region = \"Target\"\nposition = [128, 128, 25]\nsit = \"{}\"\n", built::OBJECT);
        assert_eq!(given(""), built::bare());
        assert_eq!(
            parse("user = \"sitbot\"\npassword = \"x\"\n").unwrap().config,
            built::account("sitbot", "x")
        );
        assert_eq!(given(&place), built::full());
        assert_eq!(given(&format!("{place}rlv = true\n")), built::rlv_on());
        assert_eq!(given("persist = \"cur\"\n").persist, built::PERSIST_CUR);
        assert_eq!(given("persist = \"cfg\"\n").persist, built::PERSIST_CFG);
        let script = "# settings\nrlv mode on\n\npersist\n";
        assert_eq!(given(&format!("startup = '''\n{script}'''\n")).startup, built::script(script));
        assert_eq!(
            given("[autoreply]\nmessage = \"Away\"\npause = \"2h\"\n").autoreply,
            Some(built::away())
        );
        assert_eq!(
            given("[payments]\nlimit = \"unlimited\"\nperms = [\"ctl\", \"web\"]\n").payments,
            Some(built::unlimited(&[Interface::Ctl, Interface::Web]))
        );
        assert_eq!(
            given("[payments]\nlimit = \"unlimited\"\nperms = []\n").payments,
            Some(built::unlimited(&[]))
        );
        assert_eq!(
            given("[logs]\ntransactions = \"/var/log/tx.tsv\"\n").logs,
            built::transactions_at("/var/log/tx.tsv".into())
        );
        let tables = "[perms.autoaccept]\ntp = [\"Jane Doe\"]\nanim = \"all\"\n\
                      [perms.except]\nanim = [\"01234567-9abc-defe-dcba-987654321000\"]\n";
        assert_eq!(
            given(tables).perms,
            built::rules(
                &[(Kind::Tp, &["Jane Doe"])],
                &[Kind::Anim],
                &[(Kind::Anim, &["01234567-9abc-defe-dcba-987654321000"])]
            )
        );
        assert_eq!(
            given("[payments]\nlimit = \"unlimited\"\nperms = []\nwhitelist = [\"Jane Doe\"]\n")
                .payments
                .unwrap()
                .whitelist,
            Some(built::entries(&["Jane Doe"]))
        );
    }
}
