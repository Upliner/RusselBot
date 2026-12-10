//! The bot: what it holds of its avatar's session, the login, the
//! commands it carries out and the socket they come over, permission
//! requests, the events it fires, payments, RLV and the logs. The
//! modules that put it within the operator's reach in ways of their own
//! plug into `module`, and what acts on its events plugs into `handler`:
//! the placement the avatar is held to is such a handler, and no part of
//! this crate. Reading a config file and putting the parts together is
//! left to the program.

pub mod autoreply;
pub mod avatars;
pub mod backoff;
pub mod body;
pub mod bot;
pub mod commands;
pub mod config;
pub mod control;
pub mod dialogs;
pub mod ding;
pub mod event;
pub mod events;
pub mod friends;
pub mod grouplog;
pub mod groups;
pub mod handler;
pub mod lookups;
pub mod module;
pub mod msglog;
pub mod payments;
pub mod perms;
pub mod persist;
pub mod profile;
pub mod reconciler;
pub mod rlv;
pub mod rt;
pub mod scan;
pub mod startup;
pub mod txlog;
pub mod zones;

/// The operator log, which the whole bot writes through.
pub use russel_protocol::log;
pub use russel_protocol::{debug, info};
