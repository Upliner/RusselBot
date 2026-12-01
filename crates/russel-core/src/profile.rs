//! An avatar's profile as the grid gives it, and the `profile` command's
//! text of it.

use russel_protocol::escape::escape;
use russel_protocol::names::Names;
pub use russel_protocol::profile::*;

/// The answer to `profile`: `name: value` lines. `names` as far as the
/// name service gave them; `friend` and `sees_online` from the friend
/// list.
pub fn text(profile: &Profile, names: Option<&Names>, friend: bool, sees_online: bool) -> String {
    let mut lines = vec![format!("id: {}", profile.id)];
    if let Some(names) = names {
        lines.push(format!("name: {}", escape(&names.legacy)));
        lines.push(format!("display name: {}", escape(&names.display)));
    }
    let online = match (profile.online, sees_online) {
        (true, _) => "yes",
        (false, true) => "no",
        (false, false) => "unknown",
    };
    lines.push(format!("online: {online}"));
    lines.push(format!("friend: {}", if friend { "yes" } else { "no" }));
    if let Some(born) = &profile.born {
        lines.push(format!("born: {}", escape(born)));
    }
    if let Some(partner) = profile.partner {
        lines.push(format!("partner: {partner}"));
    }
    for (key, value) in [("about", &profile.about), ("first life", &profile.first_life)] {
        if !value.is_empty() {
            lines.push(format!("{key}: {}", escape(value)));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use russel_protocol::profile::testing::{full, jane, jane_names, john};
    use uuid::Uuid;

    #[test]
    fn the_lines_of_a_profile() {
        let text = text(&full(), Some(&jane_names()), true, true);
        assert_eq!(
            text,
            format!(
                "id: {}\nname: Jane Doe\ndisplay name: JD\nonline: yes\nfriend: yes\nborn: 2010-03-14\n\
                 partner: {}\nabout: Builder.\nfirst life: Not telling.",
                jane(),
                john()
            )
        );
        let stranger = super::text(&full(), Some(&jane_names()), false, false);
        assert!(stranger.contains("\nfriend: no\n"));
    }

    #[test]
    fn lines_that_are_left_out() {
        let bare = from_udp(jane(), Uuid::nil(), "", "", "", 0);
        assert_eq!(
            text(&bare, Some(&jane_names()), false, false),
            format!("id: {}\nname: Jane Doe\ndisplay name: JD\nonline: unknown\nfriend: no", jane())
        );
        // Without names.
        assert_eq!(
            text(&bare, None, false, false),
            format!("id: {}\nonline: unknown\nfriend: no", jane())
        );
    }

    #[test]
    fn values_stay_on_their_line() {
        let several = from_udp(jane(), Uuid::nil(), "Builder.\nAsk me about sculpts.", "a\tb\\", "", 0);
        let text = text(&several, None, false, false);
        assert!(text.contains("\nabout: Builder.\\nAsk me about sculpts.\n"), "{text}");
        assert!(text.ends_with("\nfirst life: a\\tb\\\\"), "{text}");
    }

    #[test]
    fn online_status() {
        let online = full();
        let offline = Profile { online: false, ..full() };
        let line = |profile: &Profile, friend, sees| text(profile, None, friend, sees).lines().nth(1).unwrap().to_string();
        assert_eq!(line(&online, true, true), "online: yes");
        assert_eq!(line(&offline, true, true), "online: no");
        assert_eq!(line(&online, false, false), "online: yes");
        assert_eq!(line(&offline, false, false), "online: unknown");
        // A friend that hides its status.
        assert_eq!(line(&offline, true, false), "online: unknown");
    }

    #[test]
    fn the_readme_shows_this_profile() {
        let text = text(&full(), Some(&jane_names()), true, true);
        assert!(include_str!("../../../README.md").contains(&format!("```\n{text}\n```")));
    }
}
