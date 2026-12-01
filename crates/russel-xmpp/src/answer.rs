//! An owner's message to the dialogs contact, read as the `dialog` request
//! it stands for: `[<dialog>:]<number>` and `[<dialog>:].<text>`.

use russel_core::control::DialogRequest;
use russel_core::dialogs::Reply;

/// The forms, as a refusal gives them.
pub const FORMS: &str = "an answer is a button's number, `0` to ignore the dialog, or a dot and a button's label (`.Yes`), \
                         which for a text box is the text; it answers the dialog that arrived last, \
                         or with a dialog's number and a colon in front (`5:2`, `5:.Yes`) that dialog";

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The `dialog` command a message's body stands for. White space at the
/// ends of the body does not count.
pub fn dialog_request(body: &str) -> Result<DialogRequest, String> {
    let refused = || format!("\"{}\" is no answer to a dialog: {FORMS}", body.trim());
    let body = body.trim();
    // A dot first: a label, whatever it holds, for the dialog read last.
    let (which, answer) = match body.split_once(':') {
        _ if body.starts_with('.') => ("last", body),
        // A dialog's number; one too large to be any is no answer.
        Some((dialog, answer)) if digits(dialog) && dialog.parse::<u64>().is_ok() => (dialog, answer),
        Some(_) => return Err(refused()),
        None => ("last", body),
    };
    let which = which.to_string();
    if let Some(text) = answer.strip_prefix('.') {
        return Ok(DialogRequest::Reply {
            which,
            reply: Reply::Text(text.to_string()),
        });
    }
    if !digits(answer) {
        return Err(refused());
    }
    match answer.parse::<u32>().map_err(|_| refused())? {
        0 => Ok(DialogRequest::Ignore(which)),
        // The button the dialog's message gave this number, counted from 1.
        number => Ok(DialogRequest::Reply {
            which,
            reply: Reply::Button(number),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(which: &str, number: u32) -> DialogRequest {
        DialogRequest::Reply {
            which: which.into(),
            reply: Reply::Button(number),
        }
    }

    fn label(which: &str, text: &str) -> DialogRequest {
        DialogRequest::Reply {
            which: which.into(),
            reply: Reply::Text(text.into()),
        }
    }

    #[test]
    fn a_number_alone() {
        assert_eq!(dialog_request("2"), Ok(button("last", 2)));
        assert_eq!(dialog_request("1"), Ok(button("last", 1)));
        assert_eq!(dialog_request("12"), Ok(button("last", 12)));
        assert_eq!(dialog_request("02"), Ok(button("last", 2)));
        // White space at the ends does not count.
        assert_eq!(dialog_request(" 2 "), Ok(button("last", 2)));
        assert_eq!(dialog_request("2\n"), Ok(button("last", 2)));
    }

    #[test]
    fn a_dialog_named() {
        assert_eq!(dialog_request("5:2"), Ok(button("5", 2)));
        assert_eq!(dialog_request("5:.Red"), Ok(label("5", "Red")));
        assert_eq!(dialog_request("5:."), Ok(label("5", "")));
    }

    #[test]
    fn zero_ignores() {
        assert_eq!(dialog_request("0"), Ok(DialogRequest::Ignore("last".into())));
        assert_eq!(dialog_request("5:0"), Ok(DialogRequest::Ignore("5".into())));
        assert_eq!(dialog_request("00"), Ok(DialogRequest::Ignore("last".into())));
    }

    #[test]
    fn a_dot_and_a_text() {
        assert_eq!(dialog_request(".Blue"), Ok(label("last", "Blue")));
        assert_eq!(dialog_request(".open sesame"), Ok(label("last", "open sesame")));
        // The empty text, for a text box.
        assert_eq!(dialog_request("."), Ok(label("last", "")));
        // A label with a colon, and one that is a number.
        assert_eq!(dialog_request(".5:2"), Ok(label("last", "5:2")));
        assert_eq!(dialog_request(".2"), Ok(label("last", "2")));
        assert_eq!(dialog_request("5:.a:b"), Ok(label("5", "a:b")));
        // The space a phone's keyboard adds is not part of the label; one
        // inside it is.
        assert_eq!(dialog_request(".Green "), Ok(label("last", "Green")));
        assert_eq!(dialog_request(". Green"), Ok(label("last", " Green")));
    }

    #[test]
    fn not_an_answer() {
        for body in [
            "Green",
            "",
            "  ",
            ":2",
            "5:",
            "2x",
            "x:2",
            "5:Red",
            "-1",
            "1.5",
            "5 :2",
            "5: 2",
            "+2",
            "99999999999",
            "5:99999999999",
            "99999999999999999999999:1",
        ] {
            let reason = dialog_request(body).unwrap_err();
            assert!(reason.contains("a dot and a button's label"), "{body}: {reason}");
            assert!(reason.contains(&format!("\"{}\"", body.trim())), "{body}: {reason}");
        }
    }
}
