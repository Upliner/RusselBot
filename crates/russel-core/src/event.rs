//! What the main loop waits for: the grid's events, the commands of the
//! control socket, what the modules send themselves, and the operator's
//! signal.

use crate::control::{Request, Response};
use crate::payments::Interface;
use russel_protocol::net::NetEvent;
use std::any::Any;
use std::sync::mpsc::Sender;

pub enum Event {
    /// From the network threads and the workers that ask the grid.
    Net(NetEvent),
    /// A command from the control socket, to be answered on `reply`.
    Control { request: Request, reply: Sender<Response> },
    /// What a module sent through its `Port`, for that module.
    Module { from: Interface, event: Box<dyn Any + Send> },
    /// A player's word on a ding: it plays, or why it does not.
    Ding { id: u64, result: Result<(), String> },
    /// The operator asked the bot to stop.
    Signal,
}

impl From<NetEvent> for Event {
    fn from(event: NetEvent) -> Event {
        Event::Net(event)
    }
}
