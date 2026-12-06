//! What the bot knows of the dialogs scripts send its avatar, a menu of
//! buttons or a box for a text: their numbers, the ones that wait for the
//! operator, the ones that were answered or ignored, how a command names
//! one, and what an answer to one has to be. Nothing here sends anything.

use crate::events::SentBy;
use russel_protocol::escape::escape;
use russel_protocol::names::full_name;
pub use russel_protocol::surroundings::Received;
use std::collections::VecDeque;
use std::fmt;
use uuid::Uuid;

/// The one button of a dialog that is a text box (`llTextBox`).
pub const TEXT_BOX: &str = "!!llTextBox!!";
/// How many buttons of a dialog are kept, as viewers keep them.
pub const MAX_BUTTONS: usize = 12;
/// How many waiting dialogs are kept.
pub const MAX_WAITING: usize = 100;
/// How many answered and ignored dialogs are kept.
pub const MAX_CLOSED: usize = 100;
/// An answer travels in a one-byte-length field, with its end byte.
pub const MAX_ANSWER: usize = 254;

/// The forms of `<which>`, for the errors.
const WHICH_FORMS: &str = "a dialog's number, `last`, `OBJECT-UUID:CHANNEL`, the UUID of the object or of its owner, \
                           or the owner's name (`First Last`, `first.last` or one word)";

/// Who owns the object a dialog came from, as the dialog says.
#[derive(Debug, Clone, PartialEq)]
pub enum Owner {
    Avatar(String),
    Group(String),
}

impl Owner {
    fn name(&self) -> &str {
        match self {
            Owner::Avatar(name) | Owner::Group(name) => name,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// The labels, in the dialog's order.
    Buttons(Vec<String>),
    Text,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dialog {
    pub number: u64,
    pub object: Uuid,
    pub object_name: String,
    pub owner: Owner,
    pub owner_id: Option<Uuid>,
    pub text: String,
    pub channel: i32,
    pub kind: Kind,
}

impl fmt::Display for Dialog {
    /// The dialog as the answers and the operator log name it.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "dialog {} of {} <{}>", self.number, self.object_name, self.object)
    }
}

impl Dialog {
    /// The owner as the operator log names it.
    pub fn owner_words(&self) -> String {
        let id = self.owner_id.map_or(String::new(), |id| format!(" <{id}>"));
        match &self.owner {
            Owner::Avatar(name) => format!("{name}{id}"),
            Owner::Group(name) => format!("the group {name}{id}"),
        }
    }

    /// What is sent when the dialog is answered with `label` and, when
    /// one is given, `index`: a button's place, counted from 0.
    pub fn answer(&self, label: &str, index: Option<&str>) -> Result<Answer, String> {
        let number = self.number;
        let buttons = match &self.kind {
            Kind::Buttons(buttons) => buttons,
            Kind::Text if index.is_some() => {
                return Err(format!(
                    "dialog {number} is a text box and has no buttons: `dialog answer {number} TEXT`"
                ))
            }
            Kind::Text if label.len() > MAX_ANSWER => {
                return Err(format!("the text is {} bytes long; the limit is {MAX_ANSWER}", label.len()));
            }
            Kind::Text => {
                return Ok(Answer {
                    index: 0,
                    label: label.to_string(),
                })
            }
        };
        let count = match buttons.len() {
            1 => "1 button".to_string(),
            count => format!("{count} buttons"),
        };
        let place = match index {
            None => None,
            Some(given) => {
                let digits = !given.is_empty() && given.bytes().all(|b| b.is_ascii_digit());
                let place = digits.then(|| given.parse::<usize>().ok()).flatten();
                match place.filter(|place| *place < buttons.len()) {
                    Some(place) => Some(place),
                    None => {
                        return Err(format!(
                            "\"{given}\" is not the place of a button: dialog {number} has {count}, counted from 0"
                        ))
                    }
                }
            }
        };
        let place = match (place, label.is_empty()) {
            (Some(place), true) => place,
            (Some(place), false) if buttons[place] == label => place,
            (Some(place), false) => {
                return Err(format!(
                    "the button at place {place} of dialog {number} is \"{}\", not \"{label}\"",
                    buttons[place]
                ))
            }
            (None, true) => {
                return Err(format!(
                    "an empty label needs a button's place: `dialog answer {number} \"\" INDEX`; dialog {number} has {count}"
                ))
            }
            (None, false) => match buttons.iter().position(|button| button == label) {
                Some(place) => place,
                None => {
                    let shown: Vec<String> = buttons.iter().map(|button| format!("\"{button}\"")).collect();
                    return Err(format!(
                        "dialog {number} has no button \"{label}\"; its buttons are {}",
                        shown.join(", ")
                    ));
                }
            },
        };
        Ok(Answer {
            index: place as i32,
            label: buttons[place].clone(),
        })
    }
}

/// An answer as the XMPP dialogs contact takes one: a button by the number
/// the dialog's message gave it, or a text.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// A button's number, counted from 1.
    Button(u32),
    /// A button's label, or the text for a text box.
    Text(String),
}

impl Dialog {
    /// What is sent when the dialog is answered with `reply`. The errors
    /// are worded for who answers on the dialogs contact: buttons counted
    /// from 1, and no form of the `dialog` command.
    pub fn reply(&self, reply: &Reply) -> Result<Answer, String> {
        let number = self.number;
        let buttons = match (&self.kind, reply) {
            (Kind::Buttons(buttons), _) => buttons,
            (Kind::Text, Reply::Button(_)) => {
                return Err(format!(
                    "dialog {number} is a text box and has no buttons: answer with a dot and the text"
                ))
            }
            // A text box takes any text, as the command gives it one.
            (Kind::Text, Reply::Text(text)) => return self.answer(text, None),
        };
        let count = match buttons.len() {
            1 => "1 button".to_string(),
            count => format!("{count} buttons"),
        };
        match reply {
            Reply::Button(wanted) => match buttons.get((*wanted as usize).wrapping_sub(1)) {
                Some(label) => Ok(Answer {
                    index: *wanted as i32 - 1,
                    label: label.clone(),
                }),
                None => Err(format!("dialog {number} has {count}: there is no button {wanted}")),
            },
            Reply::Text(label) if label.is_empty() => Err(format!(
                "a dot alone is the empty text, which only a text box takes: dialog {number} has {count}; \
                 answer with a button's number, or a dot and its label"
            )),
            // A label that is no button's is refused as the command
            // refuses it, naming the buttons there are.
            Reply::Text(label) => self.answer(label, None),
        }
    }
}

/// What a `ScriptDialogReply` carries beside the object and the channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub index: i32,
    pub label: String,
}

/// How a dialog was closed.
#[derive(Debug, Clone, PartialEq)]
pub enum Closing {
    /// With what was sent.
    Answered(String),
    Ignored,
}

/// `<which>`, read.
#[derive(Debug, PartialEq)]
enum Which {
    Number(u64),
    Last,
    Pair(Uuid, i32),
    Id(Uuid),
    /// An avatar's full name in lower case.
    Name(String),
}

fn parse_which(given: &str) -> Result<Which, String> {
    let given = given.trim();
    if !given.is_empty() && given.bytes().all(|b| b.is_ascii_digit()) {
        return match given.parse() {
            Ok(number) => Ok(Which::Number(number)),
            Err(_) => Err(format!("no dialog {given} waits")),
        };
    }
    if given == "last" {
        return Ok(Which::Last);
    }
    if let Some((object, channel)) = given.rsplit_once(':') {
        if let Ok(object) = Uuid::parse_str(object) {
            return match channel.parse() {
                Ok(channel) => Ok(Which::Pair(object, channel)),
                Err(_) => Err(format!("\"{channel}\" is not a chat channel: a whole number of 32 bits")),
            };
        }
    }
    if let Ok(id) = Uuid::parse_str(given) {
        return Ok(Which::Id(id));
    }
    match full_name(given) {
        Some(name) => Ok(Which::Name(name)),
        None => Err(format!("\"{given}\" names no dialog: it is to be {WHICH_FORMS}")),
    }
}

/// What happened to a dialog, for whoever passes dialogs on as they come
/// and go. A dialog that is forgotten while it waits, replaced by a newer
/// one, dropped for the bound or with the session, is not among these.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A dialog began to wait.
    Began(Dialog),
    /// A dialog was answered or ignored, on a command of this origin.
    Closed(Dialog, Closing, SentBy),
}

/// The most events kept for one that never takes them.
const MAX_EVENTS: usize = 2 * (MAX_WAITING + MAX_CLOSED);

#[derive(Debug, Default)]
pub struct Dialogs {
    last_number: u64,
    /// In the order of their numbers.
    waiting: Vec<Dialog>,
    /// In the order they were closed.
    closed: VecDeque<(Dialog, Closing)>,
    changed: bool,
    /// What happened since `take_events`, oldest first.
    events: VecDeque<Event>,
}

impl Dialogs {
    /// Takes in a dialog that arrived: it waits, in place of an older one
    /// of the same object and channel.
    pub fn received(&mut self, received: Received) -> &Dialog {
        self.last_number += 1;
        let owner = match received.first_name.is_empty() {
            true => Owner::Group(received.last_name),
            false if received.last_name.is_empty() => Owner::Avatar(received.first_name),
            false => Owner::Avatar(format!("{} {}", received.first_name, received.last_name)),
        };
        let mut buttons = received.buttons;
        let kind = match buttons.len() == 1 && buttons[0] == TEXT_BOX {
            true => Kind::Text,
            false => {
                buttons.truncate(MAX_BUTTONS);
                Kind::Buttons(buttons)
            }
        };
        self.waiting
            .retain(|old| !(old.object == received.object && old.channel == received.channel));
        self.waiting.push(Dialog {
            number: self.last_number,
            object: received.object,
            object_name: received.object_name,
            owner,
            owner_id: received.owner_id.filter(|id| !id.is_nil()),
            text: received.text,
            channel: received.channel,
            kind,
        });
        if self.waiting.len() > MAX_WAITING {
            self.waiting.remove(0);
        }
        self.changed = true;
        let dialog = self.waiting.last().expect("just pushed");
        self.events.push_back(Event::Began(dialog.clone()));
        if self.events.len() > MAX_EVENTS {
            self.events.pop_front();
        }
        dialog
    }

    /// The dialogs that began to wait and those that were answered or
    /// ignored since this was last asked, in the order it happened.
    pub fn take_events(&mut self) -> Vec<Event> {
        self.events.drain(..).collect()
    }

    /// The dialogs that wait, in the order of their numbers.
    pub fn waiting(&self) -> &[Dialog] {
        &self.waiting
    }

    /// The session ended: nothing waits any more. What was closed stays.
    pub fn session_ended(&mut self) {
        self.waiting.clear();
        self.changed = true;
    }

    /// A login succeeded: whoever shows the dialogs asks again.
    pub fn session_began(&mut self) {
        self.changed = true;
    }

    /// Whether a dialog began or stopped waiting, or a session began or
    /// ended, since this was last asked.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// The waiting dialog `which` names.
    pub fn named(&self, which: &str) -> Result<&Dialog, String> {
        let nothing = || match self.waiting.is_empty() {
            true => "no dialog waits".to_string(),
            false => format!("no dialog of \"{}\" waits", which.trim()),
        };
        let last = |wanted: &dyn Fn(&Dialog) -> bool| self.waiting.iter().rev().find(|dialog| wanted(dialog)).ok_or_else(nothing);
        match parse_which(which)? {
            Which::Number(number) => {
                if let Some(dialog) = self.waiting.iter().find(|dialog| dialog.number == number) {
                    return Ok(dialog);
                }
                Err(match self.closed.iter().find(|(dialog, _)| dialog.number == number) {
                    Some((_, Closing::Answered(_))) => format!("dialog {number} was answered"),
                    Some((_, Closing::Ignored)) => format!("dialog {number} was ignored"),
                    None => format!("no dialog {number} waits"),
                })
            }
            Which::Last => self.waiting.last().ok_or_else(|| "no dialog waits".to_string()),
            Which::Pair(object, channel) => last(&|dialog| dialog.object == object && dialog.channel == channel),
            Which::Id(id) => last(&|dialog| dialog.object == id || dialog.owner_id == Some(id)),
            Which::Name(name) => {
                last(&|dialog| matches!(&dialog.owner, Owner::Avatar(owner) if full_name(owner).as_deref() == Some(name.as_str())))
            }
        }
    }

    /// Closes the waiting dialog with this number on a command of `by`,
    /// and returns it.
    pub fn close(&mut self, number: u64, closing: Closing, by: SentBy) -> Option<Dialog> {
        let at = self.waiting.iter().position(|dialog| dialog.number == number)?;
        let dialog = self.waiting.remove(at);
        self.closed.push_back((dialog.clone(), closing.clone()));
        if self.closed.len() > MAX_CLOSED {
            self.closed.pop_front();
        }
        self.changed = true;
        self.events.push_back(Event::Closed(dialog.clone(), closing, by));
        if self.events.len() > MAX_EVENTS {
            self.events.pop_front();
        }
        Some(dialog)
    }

    /// The answer to `dialog list`, and with `all` to `dialog list all`:
    /// a line for each dialog, in the order of the numbers.
    pub fn list_text(&self, all: bool) -> String {
        let mut dialogs: Vec<(&Dialog, Option<&Closing>)> = self.waiting.iter().map(|dialog| (dialog, None)).collect();
        if all {
            dialogs.extend(self.closed.iter().map(|(dialog, closing)| (dialog, Some(closing))));
            dialogs.sort_by_key(|(dialog, _)| dialog.number);
        }
        let lines: Vec<String> = dialogs.into_iter().map(|(dialog, closing)| line(dialog, closing)).collect();
        lines.join("\n")
    }
}

fn line(dialog: &Dialog, closing: Option<&Closing>) -> String {
    let (state, sent) = match closing {
        None => ("waiting", ""),
        Some(Closing::Answered(sent)) => ("answered", sent.as_str()),
        Some(Closing::Ignored) => ("ignored", ""),
    };
    let (kind, buttons): (&str, &[String]) = match &dialog.kind {
        Kind::Buttons(buttons) => ("buttons", buttons),
        Kind::Text => ("text", &[]),
    };
    let owner_kind = match dialog.owner {
        Owner::Avatar(_) => "avatar",
        Owner::Group(_) => "group",
    };
    let mut fields = vec![
        dialog.number.to_string(),
        state.to_string(),
        kind.to_string(),
        dialog.object.to_string(),
        dialog.channel.to_string(),
        dialog.owner_id.map_or("?".to_string(), |id| id.to_string()),
        owner_kind.to_string(),
        escape(dialog.owner.name()),
        escape(&dialog.object_name),
        escape(&dialog.text),
        escape(sent),
    ];
    fields.extend(buttons.iter().map(|button| escape(button)));
    fields.join("\t")
}

/// Dialogs as tests have them.
#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use super::*;

    pub const VENDOR: Uuid = Uuid::from_bytes([0x51; 16]);
    pub const JANE: Uuid = Uuid::from_bytes([0x52; 16]);

    /// A menu of `Vendor`, owned by Jane Doe.
    pub fn menu(channel: i32, buttons: &[&str]) -> Received {
        Received {
            object: VENDOR,
            object_name: "Vendor".into(),
            first_name: "Jane".into(),
            last_name: "Doe".into(),
            owner_id: Some(JANE),
            text: "Pick a colour".into(),
            channel,
            buttons: buttons.iter().map(|button| button.to_string()).collect(),
        }
    }

    pub fn text_box(channel: i32) -> Received {
        menu(channel, &[TEXT_BOX])
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    const COLOURS: [&str; 3] = ["Red", "Green", "Blue"];

    #[test]
    fn a_menu_is_read_with_its_owner_and_its_buttons_in_order() {
        let mut dialogs = Dialogs::default();
        let dialog = dialogs.received(menu(-7700, &COLOURS)).clone();
        assert_eq!(dialog.number, 1);
        assert_eq!((dialog.object, dialog.object_name.as_str()), (VENDOR, "Vendor"));
        assert_eq!(
            (dialog.owner.clone(), dialog.owner_id),
            (Owner::Avatar("Jane Doe".into()), Some(JANE))
        );
        assert_eq!((dialog.text.as_str(), dialog.channel), ("Pick a colour", -7700));
        assert_eq!(dialog.kind, Kind::Buttons(vec!["Red".into(), "Green".into(), "Blue".into()]));
        assert_eq!(dialog.to_string(), format!("dialog 1 of Vendor <{VENDOR}>"));
        assert_eq!(dialog.owner_words(), format!("Jane Doe <{JANE}>"));
    }

    #[test]
    fn a_text_box_a_group_and_a_missing_owner_id_are_told_apart() {
        let mut dialogs = Dialogs::default();
        assert_eq!(dialogs.received(text_box(5)).kind, Kind::Text);
        // Two buttons of which one is the token are buttons.
        let two = dialogs.received(menu(6, &[TEXT_BOX, "OK"])).kind.clone();
        assert_eq!(two, Kind::Buttons(vec![TEXT_BOX.into(), "OK".into()]));
        let group = Received {
            first_name: String::new(),
            last_name: "Builders".into(),
            owner_id: None,
            ..menu(7, &["OK"])
        };
        let dialog = dialogs.received(group).clone();
        assert_eq!((dialog.owner.clone(), dialog.owner_id), (Owner::Group("Builders".into()), None));
        assert_eq!(dialog.owner_words(), "the group Builders");
        // A nil UUID is no UUID, and a single name stands alone.
        let nil = Received {
            last_name: String::new(),
            owner_id: Some(Uuid::nil()),
            ..menu(8, &["OK"])
        };
        let dialog = dialogs.received(nil);
        assert_eq!((dialog.owner.clone(), dialog.owner_id), (Owner::Avatar("Jane".into()), None));
    }

    #[test]
    fn the_first_twelve_buttons_are_kept() {
        let labels: Vec<String> = (0..13).map(|n| n.to_string()).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let mut dialogs = Dialogs::default();
        let Kind::Buttons(kept) = dialogs.received(menu(1, &labels)).kind.clone() else {
            panic!("not buttons")
        };
        assert_eq!(kept.len(), 12);
        assert_eq!(kept.last().map(String::as_str), Some("11"));
    }

    #[test]
    fn numbers_count_up_and_are_not_used_twice() {
        let mut dialogs = Dialogs::default();
        let numbers: Vec<u64> = (0..3).map(|channel| dialogs.received(menu(channel, &COLOURS)).number).collect();
        assert_eq!(numbers, [1, 2, 3]);
        // After the session was lost and a new login, and after one was
        // forgotten by a replacement.
        dialogs.session_ended();
        dialogs.session_began();
        assert_eq!(dialogs.received(menu(0, &COLOURS)).number, 4);
        assert_eq!(dialogs.received(menu(0, &COLOURS)).number, 5);
    }

    #[test]
    fn a_newer_dialog_of_the_same_object_and_channel_replaces_the_older() {
        let mut dialogs = Dialogs::default();
        for _ in 0..5 {
            dialogs.received(menu(1, &COLOURS));
        }
        dialogs.received(menu(-7700, &COLOURS));
        // Dialog 6 waits; the menu sent again is 7, and 6 is gone for good.
        dialogs.received(menu(-7700, &COLOURS));
        assert_eq!(dialogs.named("7").map(|dialog| dialog.channel), Ok(-7700));
        assert_eq!(dialogs.named("6"), Err("no dialog 6 waits".into()));
        assert!(!dialogs.list_text(true).contains("\n6\t") && !dialogs.list_text(true).starts_with("6\t"));
        // Another channel of the same object waits beside it.
        dialogs.received(menu(-7701, &COLOURS));
        assert_eq!(dialogs.list_text(false).lines().count(), 3);
        // Another object on the same channel too.
        let other = Received {
            object: Uuid::from_bytes([0x61; 16]),
            ..menu(-7700, &COLOURS)
        };
        dialogs.received(other);
        assert_eq!(dialogs.list_text(false).lines().count(), 4);
    }

    #[test]
    fn the_oldest_goes_when_more_than_a_hundred_wait() {
        let mut dialogs = Dialogs::default();
        for channel in 0..=MAX_WAITING as i32 {
            dialogs.received(menu(channel, &COLOURS));
        }
        assert_eq!(dialogs.list_text(false).lines().count(), MAX_WAITING);
        assert_eq!(dialogs.named("1"), Err("no dialog 1 waits".into()));
        assert!(dialogs.named("2").is_ok());
    }

    #[test]
    fn the_end_of_a_session_forgets_what_waits_and_keeps_what_was_closed() {
        let mut dialogs = Dialogs::default();
        dialogs.received(menu(1, &COLOURS));
        dialogs.received(menu(2, &COLOURS));
        dialogs.close(1, Closing::Answered("Green".into()), SentBy::Operator);
        dialogs.session_ended();
        assert_eq!(dialogs.list_text(false), "");
        assert!(dialogs.list_text(true).starts_with("1\tanswered\t"));
        assert_eq!(dialogs.list_text(true).lines().count(), 1);
        dialogs.session_began();
        assert!(dialogs.list_text(true).starts_with("1\tanswered\t"));
    }

    #[test]
    fn a_reply_by_number_counts_the_buttons_from_one() {
        let mut dialogs = Dialogs::default();
        let dialog = dialogs.received(menu(-7700, &["-", "Up", "-"])).clone();
        let sent = |index: i32, label: &str| {
            Ok(Answer {
                index,
                label: label.into(),
            })
        };
        assert_eq!(dialog.reply(&Reply::Button(1)), sent(0, "-"));
        assert_eq!(dialog.reply(&Reply::Button(2)), sent(1, "Up"));
        assert_eq!(dialog.reply(&Reply::Button(3)), sent(2, "-"));
        // Past the buttons: the number as it was given.
        for wanted in [4, 0, u32::MAX] {
            assert_eq!(
                dialog.reply(&Reply::Button(wanted)),
                Err(format!("dialog 1 has 3 buttons: there is no button {wanted}"))
            );
        }
        let one = dialogs.received(menu(-7701, &["OK"])).clone();
        assert_eq!(
            one.reply(&Reply::Button(2)),
            Err("dialog 2 has 1 button: there is no button 2".into())
        );
    }

    #[test]
    fn a_reply_by_text_is_a_label_or_a_text_boxs_text() {
        let mut dialogs = Dialogs::default();
        let dialog = dialogs.received(menu(-7700, &COLOURS)).clone();
        assert_eq!(
            dialog.reply(&Reply::Text("Blue".into())),
            Ok(Answer {
                index: 2,
                label: "Blue".into()
            })
        );
        // A label that is no button: as the command says it.
        assert_eq!(dialog.reply(&Reply::Text("green".into())), dialog.answer("green", None));
        assert!(dialog.reply(&Reply::Text("green".into())).unwrap_err().contains("\"green\""));
        // A dot alone, for a menu.
        let reason = dialog.reply(&Reply::Text(String::new())).unwrap_err();
        assert!(
            reason.contains("only a text box takes") && reason.contains("dialog 1 has 3 buttons"),
            "{reason}"
        );
        // A text box: any text, the empty one too, up to the limit; and
        // no number.
        let text_box = dialogs.received(text_box(-7701)).clone();
        for text in ["open sesame", ""] {
            assert_eq!(
                text_box.reply(&Reply::Text(text.into())),
                Ok(Answer {
                    index: 0,
                    label: text.into()
                })
            );
        }
        let long = "x".repeat(MAX_ANSWER + 1);
        assert_eq!(text_box.reply(&Reply::Text(long.clone())), text_box.answer(&long, None));
        assert_eq!(
            text_box.reply(&Reply::Button(1)),
            Err("dialog 2 is a text box and has no buttons: answer with a dot and the text".into())
        );
    }

    #[test]
    fn no_error_of_a_reply_names_the_command_or_counts_from_zero() {
        let mut dialogs = Dialogs::default();
        let menu = dialogs.received(menu(-7700, &COLOURS)).clone();
        let text_box = dialogs.received(text_box(-7701)).clone();
        let refusals = [
            menu.reply(&Reply::Button(9)),
            menu.reply(&Reply::Text(String::new())),
            menu.reply(&Reply::Text("green".into())),
            text_box.reply(&Reply::Button(1)),
            text_box.reply(&Reply::Text("x".repeat(MAX_ANSWER + 1))),
        ];
        for refusal in refusals {
            let reason = refusal.unwrap_err();
            assert!(
                !reason.contains("dialog answer") && !reason.contains("counted from 0") && !reason.contains("INDEX"),
                "{reason}"
            );
        }
    }

    #[test]
    fn what_began_and_what_was_closed_is_kept_to_be_taken() {
        let mut dialogs = Dialogs::default();
        assert_eq!(dialogs.take_events(), []);
        let first = dialogs.received(menu(-7700, &COLOURS)).clone();
        let second = dialogs.received(text_box(-7701)).clone();
        assert_eq!(dialogs.waiting(), [first.clone(), second.clone()]);
        assert_eq!(dialogs.take_events(), [Event::Began(first.clone()), Event::Began(second.clone())]);
        assert_eq!(dialogs.take_events(), [], "taken once");
        // Answered and ignored: each with how it was closed.
        dialogs.close(first.number, Closing::Answered("Green".into()), SentBy::Operator);
        dialogs.close(second.number, Closing::Ignored, SentBy::Handler);
        assert_eq!(
            dialogs.take_events(),
            [
                Event::Closed(first, Closing::Answered("Green".into()), SentBy::Operator),
                Event::Closed(second, Closing::Ignored, SentBy::Handler)
            ]
        );
        // A number that does not wait closes nothing.
        assert!(dialogs.close(99, Closing::Ignored, SentBy::Operator).is_none());
        assert_eq!(dialogs.take_events(), []);
    }

    #[test]
    fn a_forgotten_dialog_is_no_event() {
        let mut dialogs = Dialogs::default();
        dialogs.received(menu(-7700, &COLOURS));
        dialogs.take_events();
        // Replaced: the new one began, and nothing is said of the old one.
        let again = dialogs.received(menu(-7700, &COLOURS)).clone();
        assert_eq!(dialogs.take_events(), [Event::Began(again)]);
        // The bound: the oldest is dropped without a word.
        for channel in 0..MAX_WAITING as i32 {
            dialogs.received(menu(channel, &COLOURS));
        }
        let events = dialogs.take_events();
        assert_eq!(events.len(), MAX_WAITING);
        assert!(events.iter().all(|event| matches!(event, Event::Began(_))));
        assert_eq!(dialogs.waiting().len(), MAX_WAITING);
        // The session ends: nothing waits, and no event says so.
        dialogs.session_ended();
        assert_eq!(dialogs.take_events(), []);
        assert_eq!(dialogs.waiting(), []);
        dialogs.session_began();
        assert_eq!(dialogs.take_events(), []);
    }

    #[test]
    fn events_nobody_takes_are_bounded() {
        let mut dialogs = Dialogs::default();
        for _ in 0..MAX_EVENTS {
            let number = dialogs.received(menu(-7700, &COLOURS)).number;
            dialogs.close(number, Closing::Ignored, SentBy::Operator);
        }
        assert_eq!(dialogs.take_events().len(), MAX_EVENTS);
    }

    #[test]
    fn the_flag_is_raised_by_what_changes_the_dialogs() {
        let mut dialogs = Dialogs::default();
        assert!(!dialogs.take_changed());
        dialogs.received(menu(1, &COLOURS));
        assert!(dialogs.take_changed());
        assert!(!dialogs.take_changed());
        dialogs.received(menu(1, &COLOURS));
        assert!(dialogs.take_changed());
        assert!(dialogs.close(2, Closing::Ignored, SentBy::Operator).is_some());
        assert!(dialogs.take_changed());
        assert!(dialogs.close(2, Closing::Ignored, SentBy::Operator).is_none());
        assert!(!dialogs.take_changed());
        dialogs.session_ended();
        assert!(dialogs.take_changed());
        dialogs.session_began();
        assert!(dialogs.take_changed());
    }

    #[test]
    fn closed_dialogs_are_kept_with_what_was_sent_and_only_the_last_hundred() {
        let mut dialogs = Dialogs::default();
        dialogs.received(menu(1, &COLOURS));
        assert_eq!(
            dialogs
                .close(1, Closing::Answered("Green".into()), SentBy::Operator)
                .map(|dialog| dialog.number),
            Some(1)
        );
        assert_eq!(dialogs.list_text(false), "");
        let line = dialogs.list_text(true);
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!((fields[0], fields[1], fields[10]), ("1", "answered", "Green"));
        // It cannot be closed again, and its number says why.
        assert_eq!(dialogs.close(1, Closing::Ignored, SentBy::Operator), None);
        assert_eq!(dialogs.named("1"), Err("dialog 1 was answered".into()));
        for _ in 0..MAX_CLOSED {
            let number = dialogs.received(menu(1, &COLOURS)).number;
            dialogs.close(number, Closing::Ignored, SentBy::Operator);
        }
        let all = dialogs.list_text(true);
        assert_eq!(all.lines().count(), MAX_CLOSED);
        assert!(all.starts_with("2\tignored\t"));
        assert_eq!(dialogs.named("1"), Err("no dialog 1 waits".into()));
        assert_eq!(dialogs.named("2"), Err("dialog 2 was ignored".into()));
    }

    #[test]
    fn which_is_read_in_the_order_of_its_forms() {
        assert_eq!(parse_which("6"), Ok(Which::Number(6)));
        assert_eq!(parse_which(" 0042 "), Ok(Which::Number(42)));
        assert_eq!(parse_which("last"), Ok(Which::Last));
        assert_eq!(parse_which(&format!("{VENDOR}:-7700")), Ok(Which::Pair(VENDOR, -7700)));
        assert_eq!(parse_which(&format!("{VENDOR}:0")), Ok(Which::Pair(VENDOR, 0)));
        assert_eq!(parse_which(&VENDOR.to_string()), Ok(Which::Id(VENDOR)));
        assert_eq!(parse_which("Jane Doe"), Ok(Which::Name("jane doe".into())));
        assert_eq!(parse_which("jane.doe"), Ok(Which::Name("jane doe".into())));
        assert_eq!(parse_which("jane"), Ok(Which::Name("jane resident".into())));
        // An avatar whose name is a number or `last` is written out.
        assert_eq!(parse_which("12345.resident"), Ok(Which::Name("12345 resident".into())));
        assert_eq!(parse_which("last.resident"), Ok(Which::Name("last resident".into())));
        assert_eq!(parse_which("Last"), Ok(Which::Name("last resident".into())));
        // What fits no form.
        assert!(parse_which("a b c").unwrap_err().contains("names no dialog"));
        assert!(parse_which("").unwrap_err().contains("names no dialog"));
        assert!(parse_which(&format!("{VENDOR}:4294967296"))
            .unwrap_err()
            .contains("not a chat channel"));
        assert!(parse_which(&format!("{VENDOR}:")).unwrap_err().contains("not a chat channel"));
        assert_eq!(
            parse_which("99999999999999999999999"),
            Err("no dialog 99999999999999999999999 waits".into())
        );
    }

    #[test]
    fn a_dialog_is_named_by_number_pair_uuid_owner_and_last() {
        let mut dialogs = Dialogs::default();
        dialogs.received(menu(-7700, &COLOURS));
        dialogs.received(menu(-7701, &COLOURS));
        let other = Uuid::from_bytes([0x61; 16]);
        dialogs.received(Received {
            object: other,
            first_name: "john".into(),
            last_name: "Resident".into(),
            owner_id: Some(Uuid::from_bytes([0x62; 16])),
            ..menu(-7700, &["OK"])
        });
        let number = |which: &str| dialogs.named(which).map(|dialog| dialog.number);
        assert_eq!(number("1"), Ok(1));
        assert_eq!(number("last"), Ok(3));
        assert_eq!(number(&format!("{VENDOR}:-7700")), Ok(1));
        assert_eq!(number(&format!("{VENDOR}:-7701")), Ok(2));
        // A bare UUID: the object's or the owner's, the one read last.
        assert_eq!(number(&VENDOR.to_string()), Ok(2));
        assert_eq!(number(&JANE.to_string()), Ok(2));
        assert_eq!(number(&other.to_string()), Ok(3));
        // The owner's name, in the forms of an entry.
        assert_eq!(number("jane.doe"), Ok(2));
        assert_eq!(number("JANE DOE"), Ok(2));
        assert_eq!(number("john"), Ok(3));
        // What names nothing that waits.
        assert_eq!(number(&format!("{VENDOR}:5")), Err(format!("no dialog of \"{VENDOR}:5\" waits")));
        assert_eq!(number("nobody"), Err("no dialog of \"nobody\" waits".into()));
        assert_eq!(number("9"), Err("no dialog 9 waits".into()));
    }

    #[test]
    fn a_group_is_not_named_by_its_name_and_nothing_is_named_when_nothing_waits() {
        let mut dialogs = Dialogs::default();
        for which in ["last", "jane", "7", &VENDOR.to_string()] {
            let wanted = if which == "7" { "no dialog 7 waits" } else { "no dialog waits" };
            assert_eq!(dialogs.named(which).map(|dialog| dialog.number), Err(wanted.into()), "{which}");
        }
        dialogs.received(Received {
            first_name: String::new(),
            last_name: "Builders".into(),
            ..menu(1, &["OK"])
        });
        assert_eq!(
            dialogs.named("Builders").map(|d| d.number),
            Err("no dialog of \"Builders\" waits".into())
        );
        // By its UUID the group's object is found.
        assert_eq!(dialogs.named(&JANE.to_string()).map(|d| d.number), Ok(1));
    }

    fn colours() -> Dialog {
        let mut dialogs = Dialogs::default();
        for _ in 0..5 {
            dialogs.received(menu(1, &COLOURS));
        }
        dialogs.received(menu(-7700, &COLOURS)).clone()
    }

    fn answer(index: i32, label: &str) -> Result<Answer, String> {
        Ok(Answer {
            index,
            label: label.into(),
        })
    }

    #[test]
    fn a_menu_is_answered_by_label_by_index_or_by_both() {
        let dialog = colours();
        assert_eq!(dialog.answer("Green", None), answer(1, "Green"));
        assert_eq!(dialog.answer("", Some("2")), answer(2, "Blue"));
        assert_eq!(dialog.answer("Blue", Some("2")), answer(2, "Blue"));
        assert_eq!(dialog.answer("", Some("0")), answer(0, "Red"));
    }

    #[test]
    fn a_wrong_answer_to_a_menu_says_what_is_wrong() {
        let dialog = colours();
        let refused = |label: &str, index: Option<&str>| dialog.answer(label, index).unwrap_err();
        // Labels are compared byte for byte.
        let error = refused("green", None);
        assert!(error.contains("\"green\"") && error.contains("\"Green\""), "{error}");
        let error = refused("Red", Some("2"));
        assert!(error.contains("\"Red\"") && error.contains("\"Blue\""), "{error}");
        for index in ["3", "-1", "1.0", "", "two", "99999999999999999999999"] {
            let error = refused("", Some(index));
            assert!(error.contains("has 3 buttons"), "{index}: {error}");
        }
        assert!(refused("", None).contains("needs a button's place"));
        let mut one = Dialogs::default();
        let error = one.received(menu(1, &["OK"])).answer("", Some("1")).unwrap_err();
        assert!(error.contains("has 1 button,"), "{error}");
    }

    #[test]
    fn the_first_of_two_buttons_with_one_label_is_pressed() {
        let mut dialogs = Dialogs::default();
        let dialog = dialogs.received(menu(1, &["-", "Up", "-"]));
        assert_eq!(dialog.answer("-", None), answer(0, "-"));
        assert_eq!(dialog.answer("-", Some("2")), answer(2, "-"));
    }

    #[test]
    fn a_text_box_takes_any_text_that_fits_and_no_index() {
        let mut dialogs = Dialogs::default();
        let dialog = dialogs.received(text_box(1));
        assert_eq!(dialog.answer("open sesame", None), answer(0, "open sesame"));
        assert_eq!(dialog.answer("", None), answer(0, ""));
        assert_eq!(dialog.answer(TEXT_BOX, None), answer(0, TEXT_BOX));
        assert!(dialog
            .answer("", Some("0"))
            .unwrap_err()
            .contains("is a text box and has no buttons"));
        assert!(dialog.answer(&"x".repeat(MAX_ANSWER), None).is_ok());
        let error = dialog.answer(&"x".repeat(MAX_ANSWER + 1), None).unwrap_err();
        assert!(error.contains("255 bytes") && error.contains("254"), "{error}");
    }

    #[test]
    fn the_listing_has_eleven_fields_and_then_the_buttons() {
        let dialog = colours();
        let mut dialogs = Dialogs {
            last_number: 5,
            ..Dialogs::default()
        };
        dialogs.received(menu(-7700, &COLOURS));
        let expected = format!("6\twaiting\tbuttons\t{VENDOR}\t-7700\t{JANE}\tavatar\tJane Doe\tVendor\tPick a colour\t\tRed\tGreen\tBlue");
        assert_eq!(dialogs.list_text(false), expected);
        assert_eq!(dialogs.list_text(true), expected);
        assert_eq!(dialog.number, 6);
    }

    #[test]
    fn the_listing_keeps_every_dialog_on_one_line() {
        let mut dialogs = Dialogs::default();
        dialogs.received(Received {
            object_name: "Tab\there".into(),
            first_name: String::new(),
            last_name: "Back\\slash".into(),
            owner_id: None,
            text: "1. Sit\n2. Stand\r\n".into(),
            ..menu(1, &["a\tb", "c\nd"])
        });
        dialogs.received(text_box(2));
        let text = dialogs.list_text(false);
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(lines.len(), 2);
        let fields: Vec<&str> = lines[0].split('\t').collect();
        assert_eq!(fields.len(), 13);
        assert_eq!(
            &fields[5..],
            [
                "?",
                "group",
                "Back\\\\slash",
                "Tab\\there",
                "1. Sit\\n2. Stand\\r\\n",
                "",
                "a\\tb",
                "c\\nd"
            ]
        );
        // A text box has nothing after the eleventh field.
        let fields: Vec<&str> = lines[1].split('\t').collect();
        assert_eq!((fields.len(), fields[2]), (11, "text"));
    }

    #[test]
    fn the_history_is_listed_only_with_all_in_the_order_of_the_numbers() {
        let mut dialogs = Dialogs {
            last_number: 3,
            ..Dialogs::default()
        };
        dialogs.received(menu(1, &COLOURS));
        dialogs.received(menu(2, &COLOURS));
        dialogs.received(menu(3, &COLOURS));
        // Closed out of order: the listing is by number all the same.
        dialogs.close(5, Closing::Ignored, SentBy::Operator);
        dialogs.close(4, Closing::Answered("Blue".into()), SentBy::Operator);
        assert_eq!(dialogs.list_text(false).split('\t').next(), Some("6"));
        assert_eq!(dialogs.list_text(false).lines().count(), 1);
        let all = dialogs.list_text(true);
        let rows: Vec<Vec<&str>> = all.lines().map(|line| line.split('\t').collect()).collect();
        let shown: Vec<(&str, &str, &str)> = rows.iter().map(|row| (row[0], row[1], row[10])).collect();
        assert_eq!(shown, [("4", "answered", "Blue"), ("5", "ignored", ""), ("6", "waiting", "")]);
        // An answered text box with an empty text is told by its state.
        dialogs.received(text_box(9));
        dialogs.close(7, Closing::Answered(String::new()), SentBy::Operator);
        assert!(dialogs.list_text(true).contains("7\tanswered\ttext\t"));
        assert_eq!(Dialogs::default().list_text(true), "");
    }
}
