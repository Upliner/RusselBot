//! Talks to a Second Life or OpenSimulator grid as a viewer does: the
//! login, the UDP circuit to a simulator and its messages, the
//! capabilities and their event queue, and a session that keeps an avatar
//! in a region and follows it to the next.
//!
//! The library stands alone. It reads no config file and writes no file,
//! and what it needs is given to it as values: [`login::Credentials`] for
//! [`login::login`], and what that returns for [`session::Session`].
//!
//! A session does no waiting of its own. Its network threads, and the
//! workers that ask the grid over HTTP ([`names`], [`profile`],
//! [`inventory`]), report to a [`net::Sink`], which sends
//! [`net::NetEvent`]s to a channel of the caller's. The caller hands the
//! session what arrives ([`session::Session::handle_datagram`],
//! [`session::Session::handle_caps`]), lets it run its timers
//! ([`session::Session::tick`], by [`session::Session::next_deadline`]) and
//! takes what it has to report ([`session::Session::take_events`]).
//!
//! `examples/hear.rs` is a whole program of that shape: it logs an avatar
//! in and prints the local chat it hears.
//!
//! What the library does is written to standard error through [`log`],
//! with every simulator packet once [`log::set_verbose`] is on.

pub mod caps;
pub mod escape;
pub mod friends;
pub mod inventory;
pub mod log;
pub mod login;
pub mod names;
pub mod net;
pub mod profile;
pub mod session;
pub mod surroundings;
pub mod udp {
    pub mod circuit;
    pub mod messages;
    pub mod packet;
}
pub mod xml;
