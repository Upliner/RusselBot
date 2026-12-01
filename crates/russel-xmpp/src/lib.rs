//! The XMPP gateway: the bot as an external component (XEP-0114) of an
//! XMPP server on the same host, with a contact for each avatar, one for
//! local chat and one for commands.

mod address;
mod answer;
mod channels;
mod chat;
mod conn;
pub mod gateway;
mod presence;
mod queue;
mod stanza;
mod stream;

#[cfg(test)]
mod bot_tests;

use russel_core::config::Secret;

/// The default address of the XMPP server's component port.
pub const DEFAULT_XMPP_SERVER: &str = "127.0.0.1:5347";

/// The `[xmpp]` table: the bot as an external component of an XMPP server
/// on this host.
#[derive(Debug, Clone, PartialEq)]
pub struct XmppConfig {
    /// The component's domain, in lower case.
    pub component: String,
    /// `host:port` of the server's component port, on this host.
    pub server: String,
    pub secret: Secret,
    /// Bare addresses in lower case, each once.
    pub owners: Vec<String>,
}
