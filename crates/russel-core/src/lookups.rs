//! The lookups the bot makes for its handlers: the values behind lazy
//! fields (`events::Lookup`), each asked of the grid once however many
//! handlers wait for it, and each answered, or failed, within the
//! limit of its kind (`Lookup::limit`): `msglog::NAME_WAIT`, and
//! `commands::SCAN_LIMIT` for the objects nearby. The bot feeds the answers in from what it takes
//! in anyway: the names of the message log, a group's profile, the name
//! of an experience, the owner of an object, and the list of the
//! avatar's groups.

use crate::autoreply::format_duration;
use crate::events::{Lookup, Outcome};
use crate::msglog::NAME_WAIT;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Where a lookup stands.
#[derive(Debug, Clone, PartialEq)]
enum Entry {
    /// The bot asked, and the answer is due by this moment.
    Asking(Instant),
    /// It came to this at that moment.
    Done(Outcome, Instant),
}

/// The lookups under way, and those that have come to something lately,
/// which the handlers that waited read.
#[derive(Debug, Default)]
pub struct Table {
    entries: HashMap<Lookup, Entry>,
}

/// Why a lookup that was not answered within `limit` failed.
pub fn too_late(limit: Duration) -> String {
    format!("the grid did not answer within {}", format_duration(limit))
}

impl Table {
    /// A handler has the bot look `lookup` up. True when the bot is to
    /// ask the grid now; false when it joins a lookup under way or has
    /// found the value lately. One that failed is asked again.
    pub fn ask(&mut self, lookup: Lookup, now: Instant) -> bool {
        match self.entries.get(&lookup) {
            Some(Entry::Asking(_)) | Some(Entry::Done(Ok(_), _)) => false,
            Some(Entry::Done(Err(_), _)) | None => {
                self.entries.insert(lookup, Entry::Asking(now + lookup.limit()));
                true
            }
        }
    }

    /// The lookups it keeps: under way, or answered not long ago.
    pub fn lookups(&self) -> Vec<Lookup> {
        self.entries.keys().copied().collect()
    }

    /// What has come of a lookup: `None` while it is under way, and for
    /// one nobody asked for.
    pub fn outcome(&self, lookup: &Lookup) -> Option<Outcome> {
        match self.entries.get(lookup)? {
            Entry::Asking(_) => None,
            Entry::Done(outcome, _) => Some(outcome.clone()),
        }
    }

    /// The grid answered `lookup`, or it failed. True when a handler
    /// waited for it: the handlers are to be asked for their next step.
    pub fn answer(&mut self, lookup: Lookup, outcome: Outcome, now: Instant) -> bool {
        match self.entries.get(&lookup) {
            Some(Entry::Asking(_)) => {
                self.entries.insert(lookup, Entry::Done(outcome, now));
                true
            }
            _ => false,
        }
    }

    /// Every lookup under way fails with `why`, as when the session ends.
    /// True when any did.
    pub fn fail_all(&mut self, why: &str, now: Instant) -> bool {
        let asking: Vec<Lookup> = self.asking().collect();
        for lookup in &asking {
            self.entries.insert(*lookup, Entry::Done(Err(why.to_string()), now));
        }
        !asking.is_empty()
    }

    /// The session ended: what the lookups of the lists the bot keeps
    /// found is of that session, and is forgotten, so that a login soon
    /// after does not find the list of the session before. Call it after
    /// `fail_all`: a failure stays for the handlers that waited to read,
    /// and a failed lookup is asked again in any case.
    pub fn forget_lists(&mut self) {
        self.entries
            .retain(|lookup, entry| !(lookup.is_list() && matches!(entry, Entry::Done(Ok(_), _))));
    }

    /// The avatar left the region, or the session ended: what the
    /// lookups of the objects nearby and of an object found is of that
    /// region, and is forgotten. Call it after failing those under way,
    /// as `forget_lists`.
    pub fn forget_objects(&mut self) {
        self.entries
            .retain(|lookup, entry| !(lookup.is_of_objects() && matches!(entry, Entry::Done(Ok(_), _))));
    }

    /// Every lookup of the objects nearby or of an object that is under
    /// way fails with `why`, as when the avatar leaves the region. True
    /// when any did.
    pub fn fail_objects(&mut self, why: &str, now: Instant) -> bool {
        let asking: Vec<Lookup> = self.asking().filter(Lookup::is_of_objects).collect();
        for lookup in &asking {
            self.entries.insert(*lookup, Entry::Done(Err(why.to_string()), now));
        }
        !asking.is_empty()
    }

    /// Whether `lookup` is under way.
    pub fn waits(&self, lookup: &Lookup) -> bool {
        matches!(self.entries.get(lookup), Some(Entry::Asking(_)))
    }

    /// What `lookup` found is no longer so, as a list of the avatars
    /// nearby once the avatar has left the region: it is forgotten, and
    /// the next handler that asks for it has it asked for again. A
    /// lookup under way, or one that failed, stays as it is.
    pub fn forget_found(&mut self, lookup: &Lookup) {
        if matches!(self.entries.get(lookup), Some(Entry::Done(Ok(_), _))) {
            self.entries.remove(lookup);
        }
    }

    fn asking(&self) -> impl Iterator<Item = Lookup> + '_ {
        let asking = |(lookup, entry): (&Lookup, &Entry)| matches!(entry, Entry::Asking(_)).then_some(*lookup);
        self.entries.iter().filter_map(asking)
    }

    /// The lookups that were not answered in time fail, and those that
    /// came to something a while ago are forgotten: the handlers that
    /// waited have read them. True when any failed now.
    pub fn due(&mut self, now: Instant) -> bool {
        self.entries.retain(|_, entry| match entry {
            Entry::Done(_, at) => now.saturating_duration_since(*at) < NAME_WAIT,
            Entry::Asking(_) => true,
        });
        let late: Vec<Lookup> = self
            .entries
            .iter()
            .filter_map(|(lookup, entry)| matches!(entry, Entry::Asking(due) if now >= *due).then_some(*lookup))
            .collect();
        for lookup in &late {
            self.entries.insert(*lookup, Entry::Done(Err(too_late(lookup.limit())), now));
        }
        !late.is_empty()
    }

    /// The moment the first lookup under way runs out of time.
    pub fn next_deadline(&self) -> Option<Instant> {
        let due = |entry: &Entry| match entry {
            Entry::Asking(due) => Some(*due),
            Entry::Done(..) => None,
        };
        self.entries.values().filter_map(due).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::SCAN_LIMIT;
    use crate::events::{AvatarName, Described, Found, ObjectName, Placement, Reach};
    use std::time::Duration;
    use uuid::Uuid;

    fn jane() -> Lookup {
        Lookup::Names(Uuid::from_bytes([0x1a; 16]))
    }

    fn named() -> Outcome {
        Ok(Found::Name("Builders".to_string()))
    }

    #[test]
    fn a_second_asker_joins_the_lookup_under_way() {
        let now = Instant::now();
        let mut table = Table::default();
        assert!(table.ask(jane(), now));
        assert!(!table.ask(jane(), now + Duration::from_secs(1)));
        assert_eq!(table.outcome(&jane()), None);
        assert_eq!(table.next_deadline(), Some(now + NAME_WAIT));
        assert!(table.answer(jane(), named(), now + Duration::from_secs(2)));
        assert_eq!(table.outcome(&jane()), Some(named()));
        assert_eq!(table.next_deadline(), None);
        // Found lately: nothing is asked again.
        assert!(!table.ask(jane(), now + Duration::from_secs(3)));
    }

    #[test]
    fn a_lookup_not_answered_in_time_fails() {
        let now = Instant::now();
        let mut table = Table::default();
        table.ask(jane(), now);
        assert!(!table.due(now + NAME_WAIT - Duration::from_millis(1)));
        assert!(table.due(now + NAME_WAIT));
        assert_eq!(table.outcome(&jane()), Some(Err(too_late(NAME_WAIT))));
        assert_eq!(too_late(NAME_WAIT), "the grid did not answer within 5s");
        // An answer after that changes nothing, and asking again asks.
        assert!(!table.answer(jane(), named(), now + NAME_WAIT));
        assert!(table.ask(jane(), now + NAME_WAIT));
    }

    #[test]
    fn an_answer_nobody_waited_for_is_not_kept() {
        let mut table = Table::default();
        assert!(!table.answer(jane(), named(), Instant::now()));
        assert_eq!(table.outcome(&jane()), None);
    }

    #[test]
    fn what_came_of_a_lookup_is_forgotten_after_a_while() {
        let now = Instant::now();
        let mut table = Table::default();
        table.ask(jane(), now);
        table.answer(jane(), named(), now);
        table.due(now + NAME_WAIT - Duration::from_millis(1));
        assert_eq!(table.outcome(&jane()), Some(named()));
        table.due(now + NAME_WAIT);
        assert_eq!(table.outcome(&jane()), None);
    }

    #[test]
    fn every_lookup_under_way_fails_when_the_session_ends() {
        let now = Instant::now();
        let mut table = Table::default();
        table.ask(jane(), now);
        assert!(table.fail_all("the session was lost", now));
        assert_eq!(table.outcome(&jane()), Some(Err("the session was lost".to_string())));
        assert!(!table.fail_all("the session was lost", now));
    }

    #[test]
    fn the_lists_found_are_forgotten_when_the_session_ends() {
        let now = Instant::now();
        let mut table = Table::default();
        table.ask(Lookup::Friends, now);
        table.answer(Lookup::Friends, Ok(Found::Listed), now);
        table.ask(Lookup::Groups, now);
        table.ask(jane(), now);
        table.answer(jane(), named(), now);
        assert!(table.fail_all("the session was lost", now));
        table.forget_lists();
        // The lookup under way has failed, for those that waited.
        assert_eq!(table.outcome(&Lookup::Groups), Some(Err("the session was lost".to_string())));
        // The list found is forgotten, and asked for again.
        assert_eq!(table.outcome(&Lookup::Friends), None);
        assert!(table.ask(Lookup::Friends, now));
        assert!(table.ask(Lookup::Groups, now));
        assert_eq!(table.outcome(&Lookup::Groups), None);
        // What a name came to is no list's, and stays.
        assert_eq!(table.outcome(&jane()), Some(named()));
    }

    #[test]
    fn a_list_found_that_is_no_longer_so_is_dropped() {
        let now = Instant::now();
        let mut table = Table::default();
        table.ask(Lookup::Nearby, now);
        assert!(table.waits(&Lookup::Nearby));
        table.answer(Lookup::Nearby, Ok(Found::Listed), now);
        assert!(!table.waits(&Lookup::Nearby));
        // Found lately: asking again would not ask.
        assert!(!table.ask(Lookup::Nearby, now));
        table.forget_found(&Lookup::Nearby);
        assert_eq!(table.outcome(&Lookup::Nearby), None);
        assert!(table.ask(Lookup::Nearby, now), "asked for again");
        assert!(table.waits(&Lookup::Nearby));
        // A lookup under way stays under way, and one that failed stays
        // failed for those that waited.
        table.forget_found(&Lookup::Nearby);
        assert!(table.waits(&Lookup::Nearby));
        table.answer(Lookup::Nearby, Err(too_late(NAME_WAIT)), now);
        table.forget_found(&Lookup::Nearby);
        assert_eq!(table.outcome(&Lookup::Nearby), Some(Err(too_late(NAME_WAIT))));
    }

    fn objects() -> Lookup {
        Lookup::Objects(Reach::REGION)
    }

    fn bench() -> Lookup {
        Lookup::Object(Uuid::from_bytes([0xbe; 16]))
    }

    fn described() -> Outcome {
        Ok(Found::Described(Described {
            placement: Placement::InWorld,
            distance: 5.0,
        }))
    }

    #[test]
    fn the_list_of_objects_is_due_after_thirty_seconds() {
        let now = Instant::now();
        let mut table = Table::default();
        table.ask(objects(), now);
        table.ask(bench(), now);
        table.ask(jane(), now);
        assert_eq!(table.next_deadline(), Some(now + NAME_WAIT));
        // After 5 seconds every other lookup has failed, and the list waits.
        assert!(table.due(now + NAME_WAIT));
        assert_eq!(table.outcome(&bench()), Some(Err(too_late(NAME_WAIT))));
        assert_eq!(table.outcome(&jane()), Some(Err(too_late(NAME_WAIT))));
        assert!(table.waits(&objects()));
        assert_eq!(table.next_deadline(), Some(now + SCAN_LIMIT));
        assert!(!table.due(now + SCAN_LIMIT - Duration::from_millis(1)));
        assert!(table.due(now + SCAN_LIMIT));
        assert_eq!(table.outcome(&objects()), Some(Err(too_late(SCAN_LIMIT))));
        assert_eq!(too_late(SCAN_LIMIT), "the grid did not answer within 30s");
    }

    fn named_box() -> Lookup {
        Lookup::ObjectNamed(ObjectName::of("Radio box"), Reach::REGION)
    }

    fn box_of() -> Lookup {
        Lookup::ObjectOf(Uuid::from_bytes([0xb0; 16]), Reach::metres(64))
    }

    #[test]
    fn a_lookup_of_an_object_nearby_is_due_after_thirty_seconds() {
        let now = Instant::now();
        let mut table = Table::default();
        table.ask(named_box(), now);
        table.ask(box_of(), now);
        assert_eq!(table.next_deadline(), Some(now + SCAN_LIMIT));
        // Not after 5 seconds.
        assert!(!table.due(now + NAME_WAIT));
        assert!(table.waits(&named_box()) && table.waits(&box_of()));
        assert!(table.due(now + SCAN_LIMIT));
        assert_eq!(table.outcome(&named_box()), Some(Err(too_late(SCAN_LIMIT))));
        assert_eq!(table.outcome(&box_of()), Some(Err(too_late(SCAN_LIMIT))));
    }

    #[test]
    fn the_lookups_of_an_object_nearby_are_failed_and_forgotten_with_the_stay() {
        let now = Instant::now();
        let mut table = Table::default();
        let jane_named = Lookup::Avatar(AvatarName::of("Jane Doe"));
        for lookup in [named_box(), box_of(), jane_named] {
            table.ask(lookup, now);
        }
        table.answer(named_box(), Ok(Found::Here), now);
        table.answer(jane_named, Ok(Found::Listed), now);
        // The avatar leaves the region: the one under way fails, and what
        // the other found is forgotten; the avatar's name is left alone.
        assert!(table.fail_objects("the avatar left the region", now));
        table.forget_objects();
        assert_eq!(table.outcome(&box_of()), Some(Err("the avatar left the region".to_string())));
        assert_eq!(table.outcome(&named_box()), None);
        assert!(table.ask(named_box(), now), "asked for again");
        assert_eq!(table.outcome(&jane_named), Some(Ok(Found::Listed)));
        assert!(!table.ask(jane_named, now));
    }

    #[test]
    fn the_lookups_of_objects_are_forgotten_and_the_names_of_avatars_are_not() {
        let now = Instant::now();
        let mut table = Table::default();
        for lookup in [objects(), bench(), jane(), named_box()] {
            table.ask(lookup, now);
        }
        table.answer(objects(), Ok(Found::Listed), now);
        table.answer(bench(), described(), now);
        table.answer(jane(), named(), now);
        table.answer(named_box(), Ok(Found::Here), now);
        let far = Lookup::Objects(Reach::metres(96));
        table.ask(far, now);
        // The avatar leaves the region: the lookup under way fails, and
        // what the others found is forgotten.
        assert!(table.fail_objects("the avatar left the region", now));
        assert!(!table.fail_objects("the avatar left the region", now));
        table.forget_objects();
        assert_eq!(table.outcome(&far), Some(Err("the avatar left the region".to_string())));
        assert_eq!(table.outcome(&objects()), None);
        assert_eq!(table.outcome(&bench()), None);
        assert_eq!(table.outcome(&named_box()), None);
        assert!(table.ask(objects(), now) && table.ask(bench(), now), "asked for again");
        assert_eq!(table.outcome(&jane()), Some(named()));
        assert!(!table.ask(jane(), now));
    }
}
