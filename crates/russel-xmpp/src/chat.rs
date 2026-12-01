//! What the owners receive: the local chat line, the contact and nickname
//! of an instant message, where an object's instant message goes in each
//! objects mode, a script dialog and the report of its closing, and a
//! group's lines and notices.

use super::address::{avatar_local, object_local, LOCAL, OBJECTS};
use super::channels::{Channel, ObjectsMode};
use russel_core::dialogs::{Closing, Dialog, Kind as DialogKind, Owner};
use russel_core::grouplog::{GroupMessage, Kind as GroupKind};
use russel_core::msglog::{Channel as Log, Record};

/// An avatar as a line names it: the display name with the legacy name in
/// parentheses when they differ, else either one; `None` when neither is
/// known.
fn avatar_name(legacy: &str, display: &str) -> Option<String> {
    match (legacy.trim(), display.trim()) {
        ("", "") => None,
        (legacy, "") => Some(legacy.to_string()),
        ("", display) => Some(display.to_string()),
        (legacy, display) if same_name(legacy, display) => Some(legacy.to_string()),
        (legacy, display) => Some(format!("{display} ({legacy})")),
    }
}

/// The speaker as the local chat contact names it: an avatar by its names,
/// and the object's name for an object.
pub fn speaker(record: &Record) -> String {
    if from_object(record) {
        return match record.object_name.trim() {
            "" => "(object)".to_string(),
            name => name.to_string(),
        };
    }
    avatar_name(&record.avatar_name, &record.display_name)
        .unwrap_or_else(|| record.avatar_uuid.map_or_else(|| "(someone)".to_string(), |id| id.to_string()))
}

fn from_object(record: &Record) -> bool {
    !record.object_name.is_empty() || record.object_uuid.is_some()
}

/// Whether a display name says no more than the legacy name: the same, or
/// the first name of a `Resident`, in any case.
fn same_name(legacy: &str, display: &str) -> bool {
    let first = legacy.strip_suffix(" Resident").unwrap_or(legacy);
    display.eq_ignore_ascii_case(legacy) || display.eq_ignore_ascii_case(first)
}

/// A line of chat by `name`, `how` being what follows the name for another
/// kind than plain speech: the name, `: ` and the text, and an emote as
/// the name followed by what comes after `/me`.
fn line(name: &str, how: &str, text: &str) -> String {
    if let Some(rest) = text.strip_prefix("/me") {
        if rest.starts_with(' ') || rest.starts_with('\'') {
            return format!("{name}{rest}");
        }
    }
    format!("{name}{how}: {text}")
}

/// A line of local chat as the owners read it.
pub fn chat_line(record: &Record) -> String {
    let how = match record.kind.as_str() {
        "say" => String::new(),
        "whisper" => " whispers".to_string(),
        "shout" => " shouts".to_string(),
        kind => format!(" [{kind}]"),
    };
    line(&speaker(record), &how, &record.text)
}

/// Where a recorded message goes to the owners.
#[derive(Debug, Clone, PartialEq)]
pub struct Delivery {
    /// The local part of the contact it comes from; `None` for the bare
    /// domain.
    pub from: Option<String>,
    pub body: String,
    pub nick: Option<String>,
    /// The channels that all have to be on for it to be sent.
    pub needs: &'static [Channel],
}

/// The delivery of a record, if it is one the owners receive: local chat,
/// and instant messages received (not `im_out`, nor the automatic answers
/// `im_auto`). An object's instant message goes where `mode` says.
pub fn delivery(record: &Record, mode: ObjectsMode) -> Option<Delivery> {
    match record.channel {
        Log::Chat => Some(Delivery {
            from: Some(LOCAL.to_string()),
            body: chat_line(record),
            nick: None,
            needs: &[Channel::Local],
        }),
        Log::Im if record.kind == "im_out" || record.kind == "im_auto" => None,
        Log::Im if from_object(record) => Some(match (mode, record.object_uuid) {
            // As a viewer shows it: among the chat.
            (ObjectsMode::Local, _) => Delivery {
                from: Some(LOCAL.to_string()),
                body: format!("{} [im]: {}", speaker(record), record.text),
                nick: None,
                needs: &[Channel::Objects, Channel::Local],
            },
            (ObjectsMode::Separate, Some(object)) => Delivery {
                from: Some(object_local(object)),
                body: record.text.clone(),
                nick: Some(record.object_name.clone()).filter(|name| !name.is_empty()),
                needs: &[Channel::Objects],
            },
            // An object the simulator did not name by UUID has no address
            // of its own.
            (ObjectsMode::Channel, _) | (ObjectsMode::Separate, None) => Delivery {
                from: Some(OBJECTS.to_string()),
                body: format!("{}: {}", speaker(record), record.text),
                nick: None,
                needs: &[Channel::Objects],
            },
        }),
        Log::Im => Some(match record.avatar_uuid {
            Some(avatar) => {
                let nick = match record.display_name.trim() {
                    "" => record.avatar_name.trim(),
                    display => display,
                };
                Delivery {
                    from: Some(avatar_local(&record.avatar_name, avatar)),
                    body: record.text.clone(),
                    nick: Some(nick.to_string()).filter(|nick| !nick.is_empty()),
                    needs: &[],
                }
            }
            // The grid itself: from the bare domain, with the name.
            None => Delivery {
                from: None,
                body: format!("{}: {}", speaker(record), record.text),
                nick: None,
                needs: &[],
            },
        }),
    }
}

/// A dialog's object as the dialogs contact names it.
fn dialog_object(dialog: &Dialog) -> &str {
    match dialog.object_name.trim() {
        "" => "(object)",
        name => name,
    }
}

/// A script dialog as the owners read it: its number, the object and its
/// owner, the text, and the buttons numbered from 1.
pub fn dialog_body(dialog: &Dialog) -> String {
    let owner = match &dialog.owner {
        Owner::Avatar(name) => name.clone(),
        Owner::Group(name) => format!("the group {name}"),
    };
    let mut lines = vec![format!("#{} {}, owned by {owner}", dialog.number, dialog_object(dialog))];
    if !dialog.text.is_empty() {
        lines.push(dialog.text.clone());
    }
    match &dialog.kind {
        DialogKind::Buttons(labels) => lines.extend(labels.iter().enumerate().map(|(at, label)| format!("{}. {label}", at + 1))),
        DialogKind::Text => lines.push("(text box: answer with a dot and the text)".to_string()),
    }
    lines.join("\n")
}

/// The report of a dialog that was answered or ignored.
pub fn closed_body(dialog: &Dialog, closing: &Closing) -> String {
    let what = match closing {
        Closing::Answered(sent) => format!("answered with \"{sent}\""),
        Closing::Ignored => "ignored".to_string(),
    };
    format!("#{} {}: {what}", dialog.number, dialog_object(dialog))
}

/// A group message as the owners read it: a line of chat as local chat
/// writes one, and a notice with its sender, subject, text and attachment.
pub fn group_body(message: &GroupMessage) -> String {
    let name = avatar_name(&message.avatar_name, &message.display_name);
    match message.kind {
        GroupKind::Chat | GroupKind::ChatOut => {
            let name = name.unwrap_or_else(|| message.avatar.map_or_else(|| "(someone)".to_string(), |id| id.to_string()));
            line(&name, "", &message.text)
        }
        GroupKind::Notice => {
            let mut first = "[notice]".to_string();
            if let Some(name) = name {
                first.push(' ');
                first.push_str(&name);
            }
            if !message.subject.trim().is_empty() {
                first.push_str(": ");
                first.push_str(message.subject.trim());
            }
            let mut lines = vec![first];
            if !message.text.is_empty() {
                lines.push(message.text.clone());
            }
            if !message.attachment.is_empty() {
                lines.push(format!("[attachment: {}]", message.attachment));
            }
            lines.join("\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    /// In the mode the bot starts in.
    fn delivery(record: &Record) -> Option<Delivery> {
        super::delivery(record, ObjectsMode::Local)
    }

    fn id(byte: u8) -> Uuid {
        Uuid::from_bytes([byte; 16])
    }

    fn heard(kind: &str, legacy: &str, display: &str, text: &str) -> Record {
        Record {
            channel: Log::Chat,
            time: 0,
            kind: kind.into(),
            avatar_name: legacy.into(),
            display_name: display.into(),
            object_name: String::new(),
            object_uuid: None,
            text: text.into(),
            avatar_uuid: Some(id(1)),
            offline: false,
        }
    }

    fn object(kind: &str, name: &str, text: &str) -> Record {
        Record {
            object_name: name.into(),
            object_uuid: Some(id(0xC0)),
            avatar_uuid: None,
            ..heard(kind, "Jane Doe", "Janey", text)
        }
    }

    #[test]
    fn chat_heard() {
        assert_eq!(chat_line(&heard("say", "Jane Doe", "Janey", "hi all")), "Janey (Jane Doe): hi all");
    }

    #[test]
    fn names_known_and_not() {
        assert_eq!(chat_line(&heard("say", "Jane Doe", "", "x")), "Jane Doe: x");
        assert_eq!(chat_line(&heard("say", "Jane Doe", "Jane Doe", "x")), "Jane Doe: x");
        assert_eq!(chat_line(&heard("say", "bob Resident", "bob", "x")), "bob Resident: x");
        assert_eq!(chat_line(&heard("say", "bob Resident", "Bob", "x")), "bob Resident: x");
        assert_eq!(chat_line(&heard("say", "", "Janey", "x")), "Janey: x");
        assert_eq!(chat_line(&heard("say", "", "", "x")), format!("{}: x", id(1)));
    }

    #[test]
    fn shout_and_emote() {
        assert_eq!(chat_line(&heard("shout", "bob Resident", "", "HEY")), "bob Resident shouts: HEY");
        assert_eq!(chat_line(&heard("say", "bob Resident", "", "/me waves")), "bob Resident waves");
        assert_eq!(chat_line(&heard("say", "bob Resident", "", "/me's hat")), "bob Resident's hat");
        assert_eq!(
            chat_line(&heard("whisper", "bob Resident", "", "psst")),
            "bob Resident whispers: psst"
        );
        // Only `/me ` and `/me'` are emotes.
        assert_eq!(chat_line(&heard("say", "bob Resident", "", "/meow")), "bob Resident: /meow");
    }

    #[test]
    fn object_speaking_to_its_owner() {
        assert_eq!(chat_line(&object("owner", "Collar", "ready")), "Collar [owner]: ready");
        assert_eq!(chat_line(&object("say", "Collar", "/me clicks")), "Collar clicks");
    }

    #[test]
    fn chat_goes_to_local() {
        let delivery = delivery(&heard("say", "Jane Doe", "Janey", "hi all")).unwrap();
        assert_eq!(delivery.from.as_deref(), Some("$local"));
        assert_eq!(delivery.needs, [Channel::Local]);
        assert_eq!(delivery.body, "Janey (Jane Doe): hi all");
        assert_eq!(delivery.nick, None);
    }

    #[test]
    fn ims_go_to_their_contacts() {
        let im = Record {
            channel: Log::Im,
            kind: "im".into(),
            ..heard("", "Jane Doe", "Janey", "hello")
        };
        assert_eq!(
            delivery(&im),
            Some(Delivery {
                from: Some("jane.doe".into()),
                body: "hello".into(),
                nick: Some("Janey".into()),
                needs: &[],
            })
        );
        let plain = Record {
            display_name: String::new(),
            ..im.clone()
        };
        assert_eq!(delivery(&plain).unwrap().nick.as_deref(), Some("Jane Doe"));
        let unknown = Record {
            avatar_name: String::new(),
            display_name: String::new(),
            ..im.clone()
        };
        assert_eq!(delivery(&unknown).unwrap().from, Some(id(1).to_string()));
        let sent = Record {
            kind: "im_out".into(),
            ..im.clone()
        };
        assert_eq!(delivery(&sent), None);
        let answered = Record {
            kind: "im_auto".into(),
            ..im
        };
        assert_eq!(delivery(&answered), None);
    }

    fn collar() -> Record {
        Record {
            channel: Log::Im,
            ..object("object", "Collar", "locked")
        }
    }

    #[test]
    fn object_ims_in_the_mode_local() {
        assert_eq!(
            delivery(&collar()),
            Some(Delivery {
                from: Some("$local".into()),
                body: "Collar [im]: locked".into(),
                nick: None,
                needs: &[Channel::Objects, Channel::Local],
            })
        );
        // Not an emote, whatever the text.
        let emote = Record {
            text: "/me clicks".into(),
            ..collar()
        };
        assert_eq!(delivery(&emote).unwrap().body, "Collar [im]: /me clicks");
        let unnamed = Record {
            object_name: String::new(),
            ..collar()
        };
        assert_eq!(delivery(&unnamed).unwrap().body, "(object) [im]: locked");
    }

    #[test]
    fn object_ims_in_the_mode_channel() {
        assert_eq!(
            super::delivery(&collar(), ObjectsMode::Channel),
            Some(Delivery {
                from: Some("$objects".into()),
                body: "Collar: locked".into(),
                nick: None,
                needs: &[Channel::Objects],
            })
        );
    }

    #[test]
    fn object_ims_in_the_mode_separate() {
        assert_eq!(
            super::delivery(&collar(), ObjectsMode::Separate),
            Some(Delivery {
                from: Some(format!("obj${}", id(0xC0))),
                body: "locked".into(),
                nick: Some("Collar".into()),
                needs: &[Channel::Objects],
            })
        );
        // Without a UUID: as the mode `channel` sends it.
        let unnamed = Record {
            object_uuid: None,
            ..collar()
        };
        assert_eq!(
            super::delivery(&unnamed, ObjectsMode::Separate),
            super::delivery(&unnamed, ObjectsMode::Channel)
        );
        assert_eq!(
            super::delivery(&unnamed, ObjectsMode::Separate).unwrap().from.as_deref(),
            Some("$objects")
        );
    }

    #[test]
    fn the_grids_own_ims_come_from_the_bare_domain_in_every_mode() {
        let grid = Record {
            channel: Log::Im,
            kind: "im".into(),
            avatar_uuid: None,
            ..heard("", "Second Life", "", "notice")
        };
        for mode in ObjectsMode::ALL {
            let delivery = super::delivery(&grid, mode).unwrap();
            assert_eq!(delivery.from, None);
            assert_eq!(delivery.body, "Second Life: notice");
            assert_eq!(delivery.needs, []);
        }
    }

    #[test]
    fn avatars_ims_do_not_depend_on_the_mode() {
        let im = Record {
            channel: Log::Im,
            kind: "im".into(),
            ..heard("", "Jane Doe", "Janey", "hello")
        };
        for mode in ObjectsMode::ALL {
            assert_eq!(super::delivery(&im, mode), delivery(&im));
        }
    }

    fn menu() -> Dialog {
        Dialog {
            number: 6,
            object: id(0xC0),
            object_name: "Vendor".into(),
            owner: Owner::Avatar("Jane Doe".into()),
            owner_id: Some(id(1)),
            text: "Pick a colour".into(),
            channel: -7700,
            kind: DialogKind::Buttons(vec!["Red".into(), "Green".into(), "Blue".into()]),
        }
    }

    #[test]
    fn body_of_a_menu() {
        assert_eq!(
            dialog_body(&menu()),
            "#6 Vendor, owned by Jane Doe\nPick a colour\n1. Red\n2. Green\n3. Blue"
        );
    }

    #[test]
    fn body_of_a_text_box_of_a_groups_object() {
        let door = Dialog {
            number: 8,
            object_name: "Door".into(),
            owner: Owner::Group("Builders".into()),
            text: "Code?".into(),
            kind: DialogKind::Text,
            ..menu()
        };
        assert_eq!(
            dialog_body(&door),
            "#8 Door, owned by the group Builders\nCode?\n(text box: answer with a dot and the text)"
        );
    }

    #[test]
    fn two_buttons_with_one_label_and_odd_texts() {
        let dialog = Dialog {
            text: "1. Sit\n2. Stand".into(),
            kind: DialogKind::Buttons(vec!["-".into(), "Up".into(), "-".into(), "<b>&\"x\"</b>".into()]),
            ..menu()
        };
        assert_eq!(
            dialog_body(&dialog),
            "#6 Vendor, owned by Jane Doe\n1. Sit\n2. Stand\n1. -\n2. Up\n3. -\n4. <b>&\"x\"</b>"
        );
        // No text, no name.
        let bare = Dialog {
            text: String::new(),
            object_name: String::new(),
            kind: DialogKind::Buttons(vec!["OK".into()]),
            ..menu()
        };
        assert_eq!(dialog_body(&bare), "#6 (object), owned by Jane Doe\n1. OK");
    }

    #[test]
    fn reports_of_closed_dialogs() {
        assert_eq!(
            closed_body(&menu(), &Closing::Answered("Green".into())),
            "#6 Vendor: answered with \"Green\""
        );
        assert_eq!(closed_body(&menu(), &Closing::Ignored), "#6 Vendor: ignored");
        assert_eq!(
            closed_body(&menu(), &Closing::Answered(String::new())),
            "#6 Vendor: answered with \"\""
        );
    }

    fn said(kind: GroupKind, legacy: &str, display: &str, text: &str) -> GroupMessage {
        GroupMessage {
            time: 0,
            kind,
            group: id(0x61),
            group_name: "Builders".into(),
            avatar: Some(id(1)),
            avatar_name: legacy.into(),
            display_name: display.into(),
            subject: String::new(),
            attachment: String::new(),
            text: text.into(),
            offline: false,
        }
    }

    #[test]
    fn group_lines_are_written_as_local_chat_writes_them() {
        assert_eq!(
            group_body(&said(GroupKind::Chat, "Jane Doe", "Janey", "anyone around?")),
            "Janey (Jane Doe): anyone around?"
        );
        assert_eq!(
            group_body(&said(GroupKind::Chat, "bob Resident", "", "/me waves")),
            "bob Resident waves"
        );
        assert_eq!(
            group_body(&said(GroupKind::ChatOut, "Russel Bot", "", "see you at eight")),
            "Russel Bot: see you at eight"
        );
        assert_eq!(group_body(&said(GroupKind::Chat, "", "", "x")), format!("{}: x", id(1)));
    }

    #[test]
    fn notices() {
        let notice = GroupMessage {
            subject: "Meeting".into(),
            attachment: "Agenda".into(),
            ..said(GroupKind::Notice, "Jane Doe", "", "Tonight at eight")
        };
        assert_eq!(
            group_body(&notice),
            "[notice] Jane Doe: Meeting\nTonight at eight\n[attachment: Agenda]"
        );
        // Without a subject and an attachment.
        assert_eq!(
            group_body(&said(GroupKind::Notice, "Jane Doe", "", "Tonight")),
            "[notice] Jane Doe\nTonight"
        );
        // With neither sender nor subject, and with a subject alone.
        let anonymous = GroupMessage {
            avatar: None,
            ..said(GroupKind::Notice, "", "", "Tonight")
        };
        assert_eq!(group_body(&anonymous), "[notice]\nTonight");
        let subject = GroupMessage {
            subject: "Meeting".into(),
            text: String::new(),
            ..anonymous
        };
        assert_eq!(group_body(&subject), "[notice]: Meeting");
    }
}
