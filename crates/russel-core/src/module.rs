//! What the bot offers a module that puts it within the operator's reach
//! in a way of its own, as the XMPP gateway and the web interface do: the
//! bot tells a module what it records and what changes, a module hands
//! the bot the requests it takes, and neither knows more of the other
//! than what is here.

use crate::control::{Request, Response, XmppRequest};
use crate::dialogs::{Closing, Dialog};
use crate::event::Event;
use crate::grouplog::GroupMessage;
use crate::msglog::Record;
use crate::payments::Interface;
use crate::txlog::Transaction;
use std::any::Any;
use std::sync::mpsc::Sender;
use std::time::Instant;
use uuid::Uuid;

/// What a module may ask of the bot while the bot calls it.
pub trait View {
    /// The region the avatar is in, while it is in one.
    fn region(&self) -> Option<&str>;
    /// The bot is on its way out.
    fn stopping(&self) -> bool;
    /// The answer to `status` as the interface `via` gets it. It is put
    /// together when asked for.
    fn status(&self, via: Interface) -> String;
    /// The dialogs that wait for an answer.
    fn dialogs_waiting(&self) -> Vec<Dialog>;
}

/// Something that changed since the modules were last told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change<'a> {
    /// A dialog began to wait for an answer.
    DialogBegan(&'a Dialog),
    /// A dialog was answered, ignored or dropped.
    DialogClosed(&'a Dialog, &'a Closing),
    /// The avatar's groups, as the bot knows them now, in the order of
    /// `group list`.
    Groups(&'a [(Uuid, String)]),
    /// The dialogs that wait are not what they were.
    Dialogs,
    /// The requests that wait are not what they were.
    Requests,
    /// A global, a sub or a handler was made, changed or deleted.
    Scripts,
}

/// A request a module took, for the bot to carry out as it carries out
/// the control socket's.
pub struct Asked {
    pub request: Request,
    pub reply: Sender<Response>,
    /// The module asked by itself, not its operator: the request leaves
    /// the RLV override and the operator log alone.
    pub own: bool,
    /// What the request changed is passed on to the modules at once, not
    /// with the next turn of the main loop.
    pub at_once: bool,
}

/// A module of the bot. Every method but `interface`, `event` and
/// `as_any` does nothing unless the module has a use for it.
pub trait Module {
    /// Which interface the module is: what its requests are carried out
    /// as, and where its events are sent back to.
    fn interface(&self) -> Interface;

    /// The head of the startup script has run and the bot is about to
    /// log in for the first time.
    fn start(&mut self) {}

    /// The bot is done.
    fn stop(&mut self) {}

    /// A chat or instant message was recorded.
    fn message(&mut self, _record: &Record, _now: Instant) {}

    /// A transaction was recorded.
    fn transaction(&mut self, _transaction: &Transaction) {}

    /// A group message was recorded.
    fn group_message(&mut self, _message: &GroupMessage) {}

    fn changed(&mut self, _change: &Change) {}

    /// A ding for the open pages: the name of a file of the sounds
    /// directory, checked already.
    fn ding(&mut self, _file: &str) {}

    /// Once every turn of the main loop, after the changes were passed
    /// on.
    fn turn(&mut self, _view: &dyn View) {}

    /// Something the module sent itself through its `Port`. A request
    /// that comes back is carried out, and `answered` is called then.
    fn event(&mut self, event: Box<dyn Any + Send>, view: &dyn View) -> Option<Asked>;

    /// The request `event` returned has been handed to the bot, which has
    /// answered it or will.
    fn answered(&mut self) {}

    /// An `xmpp` command, for the module that is the XMPP gateway to
    /// answer: `None` from every other.
    fn xmpp(&mut self, _request: &XmppRequest, _view: &dyn View) -> Option<Result<String, String>> {
        None
    }

    /// The module itself, for whoever knows what it is.
    fn as_any(&mut self) -> &mut dyn Any;
}

/// The way a module's threads reach the main loop: what is sent comes
/// back to the module's `event`.
#[derive(Clone)]
pub struct Port {
    events: Sender<Event>,
    from: Interface,
}

impl Port {
    pub fn new(events: Sender<Event>, from: Interface) -> Port {
        Port { events, from }
    }

    /// Sends `event` to the main loop; `false` when it is gone.
    pub fn send<T: Any + Send>(&self, event: T) -> bool {
        let event = Event::Module {
            from: self.from,
            event: Box::new(event),
        };
        self.events.send(event).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn what_a_port_sends_comes_back_as_the_modules_own() {
        let (events, incoming) = mpsc::channel();
        let port = Port::new(events, Interface::Web);
        assert!(port.clone().send(7_u32));
        let Ok(Event::Module { from, event }) = incoming.try_recv() else {
            panic!("not a module's event")
        };
        assert_eq!(from, Interface::Web);
        assert_eq!(event.downcast::<u32>().ok().as_deref(), Some(&7));
        // Once the main loop is gone, so is the port.
        drop(incoming);
        assert!(!port.send(8_u32));
    }
}
