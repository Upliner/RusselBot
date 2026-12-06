//! The handlers of the bot: the parts of it that are handed events and
//! act on them by giving the bot commands (see `russel_core::handler`).
//! `all` is the one place that says which handlers a bot has, and in
//! what order.

pub mod autoaccept;
pub mod placement;
pub mod scripted;

#[cfg(test)]
mod bot_tests;

use russel_core::config::Config;
use russel_core::handler::Handler;

/// The handlers of a bot with this config, in the order they are handed
/// events and asked for what to do next: the handler that holds the
/// placement, which answers `persist` and `home`; the handler that holds
/// the auto-accept rules, which answers `perms autoaccept`, `perms
/// revoke` and the rule lines of `perms status`; and the scripted
/// handlers, which carry out the `handler` and `autoreply` commands.
pub fn all(config: &Config) -> Vec<Box<dyn Handler>> {
    vec![
        Box::new(placement::Keeper::from_config(config)),
        Box::new(autoaccept::Accepter::from_config(config)),
        Box::new(scripted::Handlers::from_config(config)),
    ]
}
