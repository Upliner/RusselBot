//! The avatar's friends as the session keeps them, and the `friends`
//! command's listing of them.

use russel_protocol::escape::escape;
pub use russel_protocol::friends::{Friends, Status, SEE_ONLINE};
use russel_protocol::names::Names;
use std::cmp::Ordering;
use std::collections::HashMap;
use uuid::Uuid;

/// What a friend's line says of it.
fn word(status: Status) -> &'static str {
    match status {
        Status::Online => "online",
        Status::Offline => "offline",
        Status::Unknown => "?",
    }
}

/// The listing: one line each of the UUID, the status, the name and
/// the display name, separated by tabs, with `?` for a name not known.
/// Online first, then offline, then unknown; within each by name
/// without regard to case, the unnamed last, then by UUID. `None` when
/// there are no friends.
pub fn listing(friends: &Friends, names: &HashMap<Uuid, Option<Names>>) -> Option<String> {
    let named = |id: &Uuid| names.get(id).and_then(Option::as_ref);
    let mut lines: Vec<(Status, Option<String>, Uuid)> = friends
        .ids()
        .into_iter()
        .map(|id| {
            (
                friends.status(id).unwrap_or(Status::Unknown),
                named(&id).map(|n| n.legacy.to_lowercase()),
                id,
            )
        })
        .collect();
    let by_name = |a: &Option<String>, b: &Option<String>| match (a, b) {
        (Some(a), Some(b)) => a.cmp(b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    lines.sort_by(|a, b| a.0.cmp(&b.0).then(by_name(&a.1, &b.1)).then(a.2.cmp(&b.2)));
    let text: Vec<String> = lines
        .iter()
        .map(|(status, _, id)| {
            let (name, display) = match named(id) {
                Some(names) => (escape(&names.legacy), escape(&names.display)),
                None => ("?".to_string(), "?".to_string()),
            };
            format!("{id}\t{}\t{name}\t{display}", word(*status))
        })
        .collect();
    (!text.is_empty()).then(|| text.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jane() -> Uuid {
        Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap()
    }
    fn john() -> Uuid {
        Uuid::parse_str("22222222-3333-4444-5555-666666666666").unwrap()
    }
    fn ann() -> Uuid {
        Uuid::parse_str("33333333-4444-5555-6666-777777777777").unwrap()
    }
    fn zed() -> Uuid {
        Uuid::parse_str("44444444-5555-6666-7777-888888888888").unwrap()
    }
    fn names() -> HashMap<Uuid, Option<Names>> {
        let named = |legacy: &str, display: &str| {
            Some(Names {
                legacy: legacy.to_string(),
                display: display.to_string(),
            })
        };
        HashMap::from([
            (jane(), named("Jane Doe", "JD")),
            (john(), named("John Roe", "John Roe")),
            (ann(), named("Ann Poe", "Annie")),
            (zed(), named("Zed Low", "Zed")),
        ])
    }
    #[test]
    fn a_line_has_four_fields() {
        let mut friends = Friends::new(&[(jane(), SEE_ONLINE)]);
        friends.online(&[jane()]);
        assert_eq!(listing(&friends, &names()).unwrap(), format!("{}\tonline\tJane Doe\tJD", jane()));
        // Not named: `?` twice.
        for names in [HashMap::new(), HashMap::from([(jane(), None)])] {
            assert_eq!(listing(&friends, &names).unwrap(), format!("{}\tonline\t?\t?", jane()));
        }
        let odd = HashMap::from([(
            jane(),
            Some(Names {
                legacy: "Jane Doe".to_string(),
                display: "J\tD".to_string(),
            }),
        )]);
        assert_eq!(listing(&friends, &odd).unwrap(), format!("{}\tonline\tJane Doe\tJ\\tD", jane()));
        assert_eq!(listing(&Friends::new(&[]), &names()), None);
    }
    /// The README's example.
    fn example() -> Friends {
        let mut friends = Friends::new(&[(ann(), SEE_ONLINE), (john(), SEE_ONLINE), (jane(), SEE_ONLINE), (zed(), 0)]);
        friends.online(&[john(), jane()]);
        friends
    }
    #[test]
    fn online_first_then_by_name() {
        let text = listing(&example(), &names()).unwrap();
        assert_eq!(
            text,
            [
                format!("{}\tonline\tJane Doe\tJD", jane()),
                format!("{}\tonline\tJohn Roe\tJohn Roe", john()),
                format!("{}\toffline\tAnn Poe\tAnnie", ann()),
                format!("{}\t?\tZed Low\tZed", zed()),
            ]
            .join("\n")
        );
        // Without regard to case, the unnamed last, then by UUID.
        let mut friends = Friends::new(&[(jane(), SEE_ONLINE), (john(), SEE_ONLINE), (ann(), SEE_ONLINE), (zed(), SEE_ONLINE)]);
        friends.online(&[]);
        let lower = HashMap::from([
            (
                john(),
                Some(Names {
                    legacy: "anna bee".to_string(),
                    display: String::new(),
                }),
            ),
            (
                ann(),
                Some(Names {
                    legacy: "Ann Poe".to_string(),
                    display: String::new(),
                }),
            ),
        ]);
        let ids: Vec<String> = listing(&friends, &lower)
            .unwrap()
            .lines()
            .map(|line| line.split('\t').next().unwrap().to_string())
            .collect();
        assert_eq!(ids, [ann(), john(), jane(), zed()].map(|id| id.to_string()));
    }
    #[test]
    fn the_readme_shows_this_listing() {
        let listing = listing(&example(), &names()).unwrap();
        assert!(include_str!("../../../README.md").contains(&format!("```\n{listing}\n```")));
    }
}
