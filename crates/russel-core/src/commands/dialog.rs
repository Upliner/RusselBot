//! The `dialog` commands: listing the dialogs scripts have shown the
//! avatar, answering one and ignoring one. What the bot knows of the
//! dialogs is in `crate::dialogs`.

use super::*;
use crate::control::DialogRequest;
use crate::dialogs::{Answer, Closing, Dialog, Received};

impl Commands {
    /// A script showed the avatar a dialog: it waits for the operator.
    pub fn dialog_received(&mut self, received: Received) {
        let dialog = self.dialogs.received(received);
        let line = format!(
            "{dialog}, owned by {}, on channel {}: waits; `rslbot ctl dialog list` shows it and `rslbot ctl dialog answer {}` answers it",
            dialog.owner_words(),
            dialog.channel,
            dialog.number
        );
        self.tell(line);
    }

    /// Whether a dialog began or stopped waiting, or a session began or
    /// ended, since this was last asked.
    pub fn take_dialogs_changed(&mut self) -> bool {
        self.dialogs.take_changed()
    }

    /// The dialogs that began to wait and those that were answered or
    /// ignored since this was last asked, with whose command closed each,
    /// for the handlers and the modules.
    pub fn take_dialog_events(&mut self) -> Vec<crate::dialogs::Event> {
        self.dialogs.take_events()
    }

    /// Whether the dialog of this number waits.
    pub fn dialog_waits(&self, number: u64) -> bool {
        self.dialogs.waiting().iter().any(|dialog| dialog.number == number)
    }

    /// The dialogs that wait, in the order of their numbers.
    pub fn dialogs_waiting(&self) -> Vec<crate::dialogs::Dialog> {
        self.dialogs.waiting().to_vec()
    }

    /// A login succeeded: the page asks for the dialogs again.
    pub fn dialogs_session_began(&mut self) {
        self.dialogs.session_began();
    }

    /// A `dialog` command.
    pub(super) fn dialog_command<G: Grid>(&mut self, request: DialogRequest, grid: Option<&mut G>, now: Instant) -> Result<Done, String> {
        match request {
            DialogRequest::List { all } => {
                let text = self.dialogs.list_text(all);
                Ok(Done::Answer((!text.is_empty()).then_some(text)))
            }
            DialogRequest::Answer { which, label, index } => {
                self.dialog_answer(&which, grid, now, |dialog| dialog.answer(&label, index.as_deref()))
            }
            // The same answer, named as the XMPP dialogs contact names it.
            DialogRequest::Reply { which, reply } => self.dialog_answer(&which, grid, now, |dialog| dialog.reply(&reply)),
            DialogRequest::Ignore(which) => {
                let dialog = self.dialogs.named(&which)?.clone();
                self.dialogs.close(dialog.number, Closing::Ignored, self.origin.sent_by());
                let done = format!("ignored {dialog}");
                self.tell(format!("{}: dialog ignore: {done}", self.origin.tag()));
                Ok(Done::Answer(Some(done)))
            }
        }
    }

    /// Answers the waiting dialog `which` names with what `answer` makes
    /// of it, as a viewer does when its user presses a button or sends a
    /// text.
    fn dialog_answer<G: Grid>(
        &mut self,
        which: &str,
        grid: Option<&mut G>,
        now: Instant,
        answer: impl FnOnce(&Dialog) -> Result<Answer, String>,
    ) -> Result<Done, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        grid.present()?;
        let dialog = self.dialogs.named(which)?.clone();
        let answer = answer(&dialog)?;
        // The restrictions come last: a command that names no dialog or
        // no button is told that.
        let allowed = self.limits(&*grid).dialog_answer(dialog.channel);
        allowed.map_err(|refusal| self.refused(refusal))?;
        grid.answer_dialog(dialog.object, dialog.channel, answer.index, &answer.label, now)?;
        let by = self.origin.sent_by();
        self.dialogs.close(dialog.number, Closing::Answered(answer.label.clone()), by);
        let done = format!("answered {dialog} with \"{}\"", answer.label);
        self.tell(format!("{}: dialog answer: {done}", self.origin.tag()));
        Ok(Done::Answer(Some(done)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{Call, FakeGrid};
    use crate::dialogs::testing::{menu, text_box, VENDOR};
    use crate::rlv::Who;
    use std::sync::mpsc::{self, Receiver};

    const COLOURS: [&str; 3] = ["Red", "Green", "Blue"];

    fn collar() -> Uuid {
        Uuid::from_bytes([0xC0; 16])
    }

    struct Rig {
        commands: Commands,
        grid: FakeGrid,
        now: Instant,
    }

    impl Rig {
        fn new() -> Rig {
            Rig {
                commands: Commands::default(),
                grid: FakeGrid::default(),
                now: Instant::now(),
            }
        }

        /// Dialog 6 waits: the menu of `Vendor` on channel -7700.
        fn with_six() -> Rig {
            let mut rig = Rig::new();
            for _ in 0..5 {
                rig.commands.dialog_received(menu(1, &COLOURS));
            }
            rig.commands.dialog_received(menu(-7700, &COLOURS));
            rig.commands.take_told();
            take_refusals();
            rig
        }

        fn run_as(&mut self, origin: Origin, request: DialogRequest, connected: bool) -> Receiver<Response> {
            let (reply, answer) = mpsc::channel();
            let grid = connected.then_some(&mut self.grid);
            self.commands.handle_from(origin, Request::Dialog(request), reply, grid, self.now);
            answer
        }

        fn run(&mut self, request: DialogRequest) -> Receiver<Response> {
            self.run_as(Origin::Operator, request, true)
        }

        fn answer(&mut self, which: &str, label: &str, index: Option<&str>) -> Receiver<Response> {
            self.run(DialogRequest::Answer {
                which: which.into(),
                label: label.into(),
                index: index.map(str::to_string),
            })
        }

        fn list(&mut self, all: bool) -> String {
            ok(&self.run(DialogRequest::List { all })).unwrap_or_default()
        }

        fn hold(&mut self, text: &str) {
            let (behaviour, option) = match text.split_once(':') {
                Some((behaviour, option)) => (behaviour, Some(option)),
                None => (text, None),
            };
            self.grid.kept.set(Who::Object(collar()), "Collar", behaviour, option);
        }

        fn calls(&mut self) -> Vec<Call> {
            std::mem::take(&mut self.grid.calls)
        }
    }

    fn ok(answer: &Receiver<Response>) -> Option<String> {
        match answer.try_recv() {
            Ok(Response::Ok(text)) => text,
            other => panic!("expected success, got {other:?}"),
        }
    }

    fn error(answer: &Receiver<Response>) -> String {
        match answer.try_recv() {
            Ok(Response::Error(reason)) => reason,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    fn sent(index: i32, label: &str) -> Vec<Call> {
        vec![Call::AnswerDialog(VENDOR, -7700, index, label.into())]
    }

    #[test]
    fn a_dialog_that_arrives_waits_and_is_logged_with_the_way_to_answer_it() {
        let mut rig = Rig::new();
        for _ in 0..5 {
            rig.commands.dialog_received(menu(1, &COLOURS));
        }
        rig.commands.take_told();
        rig.commands.dialog_received(menu(-7700, &COLOURS));
        let told = rig.commands.take_told();
        assert_eq!(told.len(), 1);
        for part in [
            "dialog 6 of Vendor <",
            "Jane Doe",
            "channel -7700",
            "`rslbot ctl dialog list`",
            "`rslbot ctl dialog answer 6`",
        ] {
            assert!(told[0].contains(part), "{part}: {}", told[0]);
        }
        assert!(told[0].contains(&VENDOR.to_string()));
        // Nothing is sent on its account, and nothing is answered by itself.
        assert_eq!(rig.calls(), []);
        assert!(rig.list(false).lines().last().unwrap().starts_with("6\twaiting\tbuttons\t"));
        assert!(rig.commands.take_dialogs_changed());
    }

    #[test]
    fn an_answer_by_label_sends_the_place_and_closes_the_dialog() {
        let mut rig = Rig::with_six();
        let done = ok(&rig.answer("6", "Green", None)).unwrap();
        assert_eq!(rig.calls(), sent(1, "Green"));
        assert_eq!(done, format!("answered dialog 6 of Vendor <{VENDOR}> with \"Green\""));
        assert_eq!(rig.commands.take_told(), [format!("control: dialog answer: {done}")]);
        assert!(!rig.list(false).contains("\n6\t"));
        let all = rig.list(true);
        let closed: Vec<&str> = all.lines().last().unwrap().split('\t').collect();
        assert_eq!((closed[0], closed[1], closed[10]), ("6", "answered", "Green"));
        // It is not answered a second time.
        assert_eq!(error(&rig.answer("6", "Red", None)), "dialog 6 was answered");
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn an_answer_by_index_sends_that_buttons_label() {
        let mut rig = Rig::with_six();
        ok(&rig.answer("6", "", Some("2")));
        assert_eq!(rig.calls(), sent(2, "Blue"));
        let mut rig = Rig::with_six();
        ok(&rig.answer(&format!("{VENDOR}:-7700"), "Blue", Some("2")));
        assert_eq!(rig.calls(), sent(2, "Blue"));
    }

    #[test]
    fn a_wrong_answer_sends_nothing_leaves_the_dialog_waiting_and_is_logged() {
        let mut rig = Rig::with_six();
        let wrong: [(&str, Option<&str>, &str); 4] = [
            ("green", None, "\"green\""),
            ("Red", Some("2"), "\"Blue\""),
            ("", Some("3"), "has 3 buttons"),
            ("", None, "needs a button's place"),
        ];
        for (label, index, part) in wrong {
            let reason = error(&rig.answer("6", label, index));
            assert!(reason.contains(part), "{label:?} {index:?}: {reason}");
            assert_eq!(rig.calls(), []);
            assert_eq!(take_refusals(), [format!("control: dialog answer refused: {reason}")]);
        }
        assert!(rig.list(false).contains("\n6\twaiting\t"));
        assert_eq!(rig.commands.take_told(), [] as [String; 0]);
    }

    #[test]
    fn the_first_of_two_equal_labels_is_pressed() {
        let mut rig = Rig::new();
        rig.commands.dialog_received(menu(-7700, &["-", "Up", "-"]));
        ok(&rig.answer("last", "-", None));
        assert_eq!(rig.calls(), sent(0, "-"));
    }

    #[test]
    fn a_text_box_is_answered_with_a_text_or_with_none() {
        let mut rig = Rig::new();
        rig.commands.dialog_received(text_box(-7700));
        let reason = error(&rig.answer("1", "", Some("0")));
        assert!(reason.contains("is a text box and has no buttons"), "{reason}");
        assert_eq!(rig.calls(), []);
        ok(&rig.answer("1", "open sesame", None));
        assert_eq!(rig.calls(), sent(0, "open sesame"));
        assert!(rig.list(true).contains("1\tanswered\ttext\t"));
        assert!(rig.list(true).ends_with("\topen sesame"));
        rig.commands.dialog_received(text_box(-7700));
        ok(&rig.answer("2", "", None));
        assert_eq!(rig.calls(), sent(0, ""));
    }

    #[test]
    fn an_answer_needs_the_avatar_in_a_region_and_the_list_does_not() {
        let mut rig = Rig::with_six();
        ok(&rig.answer("6", "Red", None));
        rig.calls();
        // Between logins: the session's end forgot what waited.
        rig.commands.dialog_received(menu(3, &COLOURS));
        rig.commands.session_lost();
        let request = DialogRequest::Answer {
            which: "last".into(),
            label: "Yes".into(),
            index: None,
        };
        assert_eq!(error(&rig.run_as(Origin::Operator, request.clone(), false)), NOT_CONNECTED);
        let listed = ok(&rig.run_as(Origin::Operator, DialogRequest::List { all: true }, false)).unwrap();
        assert!(listed.starts_with("6\tanswered\t") && listed.lines().count() == 1, "{listed}");
        assert_eq!(ok(&rig.run_as(Origin::Operator, DialogRequest::List { all: false }, false)), None);
        // In a region that is being left the answer is refused too.
        rig.grid.offline = true;
        assert!(rig
            .run_as(Origin::Operator, request, true)
            .try_recv()
            .is_ok_and(|r| matches!(r, Response::Error(_))));
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn nothing_waits_is_said_when_nothing_does() {
        let mut rig = Rig::new();
        assert_eq!(error(&rig.answer("last", "Yes", None)), "no dialog waits");
        assert_eq!(rig.list(false), "");
        assert_eq!(ok(&rig.run(DialogRequest::List { all: false })), None);
    }

    #[test]
    fn a_stale_number_does_not_answer_the_menu_that_took_its_place() {
        let mut rig = Rig::with_six();
        rig.commands.dialog_received(menu(-7700, &COLOURS));
        assert_eq!(error(&rig.answer("6", "Red", None)), "no dialog 6 waits");
        assert_eq!(rig.calls(), []);
        assert!(rig.list(false).contains("\n7\twaiting\t"));
    }

    #[test]
    fn ignoring_sends_nothing_and_closes_the_dialog() {
        let mut rig = Rig::with_six();
        rig.hold("sendchat");
        let done = ok(&rig.run(DialogRequest::Ignore("6".into()))).unwrap();
        assert_eq!(done, format!("ignored dialog 6 of Vendor <{VENDOR}>"));
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.take_told(), [format!("control: dialog ignore: {done}")]);
        assert!(rig.list(true).lines().last().unwrap().starts_with("6\tignored\t"));
        assert_eq!(error(&rig.run(DialogRequest::Ignore("6".into()))), "dialog 6 was ignored");
        // Ignoring needs no region.
        rig.commands.dialog_received(menu(4, &COLOURS));
        ok(&rig.run_as(Origin::Operator, DialogRequest::Ignore("last".into()), false));
    }

    #[test]
    fn the_list_leaves_no_line_in_the_log() {
        let mut rig = Rig::with_six();
        rig.list(false);
        rig.list(true);
        assert_eq!(rig.commands.take_told(), [] as [String; 0]);
        assert_eq!(take_refusals(), [] as [String; 0]);
    }

    // ------------------------------------------------- RLV restrictions

    /// Dialog 1 waits on channel 0 with the button `Yes`.
    fn on_channel_zero() -> Rig {
        let mut rig = Rig::new();
        rig.commands.dialog_received(menu(0, &["Yes", "No"]));
        rig
    }

    fn held_back(answer: &Receiver<Response>, rule: &str) -> String {
        let reason = error(answer);
        assert!(
            reason.starts_with(&format!("refused by RLV: {rule}, held by Collar <{}>", collar()))
                && reason.contains("`rslbot ctl rlv mode override`"),
            "{reason}"
        );
        reason
    }

    #[test]
    fn an_answer_on_channel_zero_is_refused_under_sendchat_and_redirchat() {
        for rule in ["sendchat", "redirchat:55"] {
            let mut rig = on_channel_zero();
            rig.hold(rule);
            held_back(&rig.answer("1", "Yes", None), rule);
            assert_eq!(rig.calls(), [], "{rule}");
            assert!(rig.list(false).starts_with("1\twaiting\t"), "{rule}");
        }
    }

    #[test]
    fn a_command_that_names_no_button_is_told_that_before_the_restriction() {
        let mut rig = on_channel_zero();
        rig.hold("sendchat");
        assert!(error(&rig.answer("1", "yes", None)).contains("has no button \"yes\""));
        assert_eq!(error(&rig.answer("9", "Yes", None)), "no dialog 9 waits");
    }

    #[test]
    fn an_answer_on_another_channel_is_held_to_nothing() {
        let mut rig = Rig::new();
        rig.commands.dialog_received(menu(-7700, &["Yes", "No"]));
        for rule in ["sendchat", "sendchannel", "sendchannel_except:-7700", "redirchat:55", "chatnormal"] {
            rig.hold(rule);
        }
        ok(&rig.answer("1", "Yes", None));
        assert_eq!(rig.calls(), sent(0, "Yes"));
    }

    #[test]
    fn the_exempt_command_and_rlv_off_let_the_answer_through() {
        let request = DialogRequest::Answer {
            which: "1".into(),
            label: "Yes".into(),
            index: None,
        };
        let mut rig = on_channel_zero();
        rig.hold("sendchat");
        ok(&rig.run_as(Origin::Exempt, request.clone(), true));
        assert_eq!(rig.calls(), [Call::AnswerDialog(VENDOR, 0, 0, "Yes".into())]);
        let mut rig = on_channel_zero();
        rig.hold("sendchat");
        rig.grid.rlv_off = true;
        ok(&rig.run(request));
        assert_eq!(rig.calls(), [Call::AnswerDialog(VENDOR, 0, 0, "Yes".into())]);
    }

    #[test]
    fn a_redirection_that_names_no_channel_holds_nothing_back() {
        let mut rig = on_channel_zero();
        rig.hold("redirchat:abc");
        rig.hold("rediremote:55");
        ok(&rig.answer("1", "Yes", None));
    }

    // ------------------------------------------------- whose command

    /// What the dialogs' events say of how each was closed since the last
    /// look, with whose command it was.
    fn closings(rig: &mut Rig) -> Vec<(u64, Closing, SentBy)> {
        let events = rig.commands.take_dialog_events();
        let closed = events.into_iter().filter_map(|event| match event {
            crate::dialogs::Event::Closed(dialog, closing, by) => Some((dialog.number, closing, by)),
            crate::dialogs::Event::Began(_) => None,
        });
        closed.collect()
    }

    #[test]
    fn a_closed_dialog_says_whose_command_closed_it() {
        let handler = Origin::Handler(crate::handler::Standing::Held);
        let answer = |which: &str| DialogRequest::Answer {
            which: which.into(),
            label: "Green".into(),
            index: None,
        };
        let reply = |which: &str| DialogRequest::Reply {
            which: which.into(),
            reply: crate::dialogs::Reply::Button(2),
        };
        let ignore = |which: &str| DialogRequest::Ignore(which.into());
        // The operator's answer and ignore, the XMPP dialogs contact's
        // reply (which comes as the operator's), and a handler's.
        let cases: [(Origin, DialogRequest, Closing, SentBy); 6] = [
            (Origin::Operator, answer("6"), Closing::Answered("Green".into()), SentBy::Operator),
            (Origin::Operator, ignore("6"), Closing::Ignored, SentBy::Operator),
            (Origin::Operator, reply("6"), Closing::Answered("Green".into()), SentBy::Operator),
            (Origin::Page, ignore("6"), Closing::Ignored, SentBy::Operator),
            (handler, answer("6"), Closing::Answered("Green".into()), SentBy::Handler),
            (handler, ignore("6"), Closing::Ignored, SentBy::Handler),
        ];
        for (origin, request, closing, by) in cases {
            let mut rig = Rig::with_six();
            rig.commands.take_dialog_events();
            ok(&rig.run_as(origin, request.clone(), true));
            assert_eq!(closings(&mut rig), [(6, closing, by)], "{origin:?} {request:?}");
        }
        // The handler's line says `handler`, as the operator's says
        // `control`.
        let mut rig = Rig::with_six();
        ok(&rig.run_as(handler, answer("6"), true));
        let told = rig.commands.take_told();
        assert_eq!(
            told,
            [format!(
                "handler: dialog answer: answered dialog 6 of Vendor <{VENDOR}> with \"Green\""
            )]
        );
    }

    #[test]
    fn a_refused_answer_closes_nothing() {
        // Scenario "A refused answer" of "Dialog closed events".
        let handler = Origin::Handler(crate::handler::Standing::Held);
        for origin in [Origin::Operator, handler] {
            let mut rig = Rig::with_six();
            rig.commands.take_dialog_events();
            let request = DialogRequest::Answer {
                which: "6".into(),
                label: "green".into(),
                index: None,
            };
            error(&rig.run_as(origin, request, true));
            assert_eq!(closings(&mut rig), [], "{origin:?}");
            assert!(rig.commands.dialog_waits(6));
            take_refusals();
        }
        // Nor does one held back by RLV, or one of a dialog that does not
        // wait.
        let mut rig = on_channel_zero();
        rig.commands.take_dialog_events();
        rig.hold("sendchat");
        error(&rig.answer("1", "Yes", None));
        error(&rig.answer("2", "Yes", None));
        assert_eq!(closings(&mut rig), []);
        assert!(rig.commands.dialog_waits(1) && !rig.commands.dialog_waits(2));
    }
}
