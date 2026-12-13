//! The flag that tells the bot that the scripts changed, for the page's
//! Scripts tab: raised by every change of a global, a sub or a handler,
//! by an action's write and by the rate limit, and by nothing that only
//! reads, fires or pauses.

use super::*;
use russel_core::commands::Origin;
use russel_core::handler::Handler as _;

impl Rig {
    /// Carries out a command line as the bot offers it to the handlers,
    /// and gives whether it raised the flag.
    fn changes(&mut self, line: &str) -> bool {
        let args = split(line).unwrap();
        let request = Request::decode(request_line(&args).as_bytes()).unwrap();
        let answer = russel_core::handler::Handler::command(&mut self.handlers, &request, Origin::Operator, &self.sight, self.now);
        assert!(matches!(answer, Some(Ok(_))), "{line}: {answer:?}");
        self.handlers.take_changed()
    }
}

#[test]
fn each_change_raises_the_flag_once() {
    let mut rig = Rig::new();
    for line in [
        "global trusted type set<Avatar>",
        "global trusted add \"Jane Doe\"",
        "global trusted remove \"Jane Doe\"",
        "global trusted clear",
        "global trusted delete",
        "handler greet event im:avatar",
        "handler greet param message type string",
        "handler greet param message set Away",
        "handler greet filter expression $ev.offline == false",
        "handler greet filter remove 1",
        "handler greet pause period 10m",
        "handler greet pause key $ev.sender",
        "handler greet rate limit 20",
        "handler greet action im $ev.sender $params.message",
        "handler greet enable",
        "handler greet disable",
        "sub twice \"say one\"",
        "sub twice delete",
        "perms autoaccept tp all",
        "perms revoke tp all",
        "autoreply message Away",
        "handler greet delete",
    ] {
        assert!(rig.changes(line), "{line}");
        assert!(!rig.handlers.take_changed(), "{line}: raised twice");
    }
}

#[test]
fn a_read_raises_no_flag() {
    let mut rig = Rig::new();
    rig.changes("global trusted type set<Avatar>");
    rig.changes("handler greet event im:avatar");
    rig.changes("handler greet param known type set<Avatar>");
    rig.changes("handler greet pause period 10m");
    rig.changes("sub twice \"say one\"");
    for line in [
        "global",
        "global trusted show",
        "handler list",
        "handler greet show",
        "handler greet param",
        "handler greet param known show",
        "sub list",
        "sub twice show",
        "perms status",
        "autoreply status",
        "handler greet pause start",
        "handler greet pause reset",
    ] {
        assert!(!rig.changes(line), "{line}");
    }
}

#[test]
fn an_action_s_write_raises_it_and_a_firing_that_writes_nothing_does_not() {
    let mut rig = Rig::new();
    rig.changes("global last type string");
    rig.set(&["note event im:avatar", "note action global last set $ev.text", "note enable"]);
    rig.set(&[
        "quiet event im:avatar",
        "quiet pause period 10m",
        "quiet action im $ev.sender hi",
        "quiet enable",
    ]);
    rig.handlers.take_changed();
    rig.fire(&janes("hello"));
    assert!(rig.handlers.take_changed(), "the write of `note`");
    assert_eq!(rig.count(), 1, "`quiet` answered");
    rig.set(&["note disable"]);
    rig.handlers.take_changed();
    // `quiet` fires, sends and starts its pause, and writes nothing.
    rig.fire(&janes("hello"));
    assert_eq!(rig.count(), 0, "in its pause since the first message");
    rig.later(601);
    rig.fire(&janes("again"));
    assert_eq!(rig.count(), 1);
    assert!(!rig.handlers.take_changed());
}

#[test]
fn the_rate_limit_raises_it() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet rate limit 1",
        "greet action im $ev.sender hi",
        "greet enable",
    ]);
    rig.handlers.take_changed();
    rig.fire(&janes("one"));
    assert!(!rig.handlers.take_changed());
    rig.fire(&janes("two"));
    assert!(rig.state("greet").starts_with("disabled by its rate limit"));
    assert!(rig.handlers.take_changed());
}
