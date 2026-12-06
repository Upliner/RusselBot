//! The avatar's friends and which of them are online, as the login and the
//! simulator's notices tell it. No session and no clock.

use std::collections::HashMap;
use uuid::Uuid;

/// The right a friend grants to see when it is online
/// (`LLRelationship::GRANT_ONLINE_STATUS`).
pub const SEE_ONLINE: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Friend {
    /// It lets the avatar see when it is online.
    sees_online: bool,
    /// The simulator's notices say it is online.
    online: bool,
}

/// What a friend's line says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Online,
    Offline,
    /// It does not let the avatar see.
    Unknown,
}

/// The friends of the avatar for one login.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Friends(HashMap<Uuid, Friend>);

impl Friends {
    /// The friends the login named, each with the rights it grants the
    /// avatar; none counts as online yet.
    pub fn new(list: &[(Uuid, i32)]) -> Friends {
        let friend = |rights: i32| Friend {
            sees_online: rights & SEE_ONLINE != 0,
            online: false,
        };
        Friends(list.iter().map(|(id, rights)| (*id, friend(*rights))).collect())
    }

    /// The simulator says these avatars came online; strangers are no
    /// concern. Returns the friends that count as online now and did
    /// not before, in the notice's order.
    pub fn online(&mut self, ids: &[Uuid]) -> Vec<Uuid> {
        self.set_online(ids, true)
    }

    /// The simulator says these avatars went offline. Returns the
    /// friends that counted as online and now count as offline.
    pub fn offline(&mut self, ids: &[Uuid]) -> Vec<Uuid> {
        self.set_online(ids, false)
    }

    /// Sets what the notice says and returns the friends whose `status`
    /// it changed: none that hides its status, whose status stays
    /// `Unknown`, and none that the notice tells nothing new of.
    fn set_online(&mut self, ids: &[Uuid], online: bool) -> Vec<Uuid> {
        let mut changed = Vec::new();
        for id in ids {
            let before = self.status(*id);
            if let Some(friend) = self.0.get_mut(id) {
                friend.online = online;
            }
            if self.status(*id) != before && !changed.contains(id) {
                changed.push(*id);
            }
        }
        changed
    }

    /// `id` ended the friendship. Returns whether it was a friend.
    pub fn ended(&mut self, id: Uuid) -> bool {
        self.0.remove(&id).is_some()
    }

    /// `id` accepted the avatar's offer of friendship: a friend that lets
    /// the avatar see when it is online. Returns whether it is new.
    pub fn accepted(&mut self, id: Uuid) -> bool {
        let new = !self.0.contains_key(&id);
        let friend = self.0.entry(id).or_insert(Friend {
            sees_online: true,
            online: false,
        });
        friend.sees_online = true;
        new
    }

    /// The friend `id` changed the rights it grants the avatar to `rights`.
    /// Whether it is online stays as the notices said, hidden or not.
    pub fn rights_changed(&mut self, id: Uuid, rights: i32) {
        if let Some(friend) = self.0.get_mut(&id) {
            friend.sees_online = rights & SEE_ONLINE != 0;
        }
    }

    pub fn is_friend(&self, id: Uuid) -> bool {
        self.0.contains_key(&id)
    }

    /// Whether `id` is a friend that lets the avatar see when it is online.
    pub fn sees_online(&self, id: Uuid) -> bool {
        self.0.get(&id).is_some_and(|friend| friend.sees_online)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every friend, in no particular order.
    pub fn ids(&self) -> Vec<Uuid> {
        self.0.keys().copied().collect()
    }

    pub fn status(&self, id: Uuid) -> Option<Status> {
        self.0.get(&id).map(|friend| match friend {
            Friend { sees_online: false, .. } => Status::Unknown,
            Friend { online: true, .. } => Status::Online,
            Friend { online: false, .. } => Status::Offline,
        })
    }

    /// How many friends are listed as online.
    pub fn online_count(&self) -> usize {
        self.0.keys().filter(|id| self.status(**id) == Some(Status::Online)).count()
    }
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

    fn stranger() -> Uuid {
        Uuid::from_bytes([0x99; 16])
    }

    fn status(friends: &Friends, id: Uuid) -> Option<Status> {
        friends.status(id)
    }

    #[test]
    fn who_is_online() {
        let mut friends = Friends::new(&[(jane(), SEE_ONLINE), (john(), 3)]);
        assert_eq!(status(&friends, jane()), Some(Status::Offline));
        friends.online(&[jane()]);
        assert_eq!(status(&friends, jane()), Some(Status::Online));
        assert_eq!(friends.online_count(), 1);
        friends.offline(&[jane()]);
        assert_eq!(status(&friends, jane()), Some(Status::Offline));
        // A notice about a stranger adds nobody.
        friends.online(&[stranger()]);
        assert!(!friends.is_friend(stranger()));
        assert_eq!(friends.len(), 2);
        // A new login starts offline.
        friends.online(&[jane()]);
        let again = Friends::new(&[(jane(), SEE_ONLINE)]);
        assert_eq!(status(&again, jane()), Some(Status::Offline));
    }

    #[test]
    fn friendships_that_end_or_begin() {
        let mut friends = Friends::new(&[(jane(), SEE_ONLINE)]);
        friends.online(&[jane()]);
        assert!(friends.ended(jane()));
        assert!(!friends.is_friend(jane()) && friends.status(jane()).is_none());
        assert!(!friends.ended(jane()));
        // An accepted offer: a friend that shows its status, online once
        // the notice comes.
        assert!(friends.accepted(ann()));
        assert_eq!(status(&friends, ann()), Some(Status::Offline));
        friends.online(&[ann()]);
        assert_eq!(status(&friends, ann()), Some(Status::Online));
        assert!(!friends.accepted(ann()));
        assert_eq!(status(&friends, ann()), Some(Status::Online));
    }

    #[test]
    fn friends_that_hide_their_status() {
        let mut friends = Friends::new(&[(john(), 0), (jane(), SEE_ONLINE)]);
        assert_eq!(status(&friends, john()), Some(Status::Unknown));
        assert!(!friends.sees_online(john()) && friends.sees_online(jane()));
        // Whatever notices arrive.
        friends.online(&[john()]);
        assert_eq!(status(&friends, john()), Some(Status::Unknown));
        // Shown again: the notice that came meanwhile counts.
        friends.rights_changed(john(), SEE_ONLINE | 2);
        assert_eq!(status(&friends, john()), Some(Status::Online));
        // Hidden while the bot runs.
        friends.online(&[jane()]);
        friends.rights_changed(jane(), 2);
        assert_eq!(status(&friends, jane()), Some(Status::Unknown));
        assert_eq!(friends.online_count(), 1);
        // Rights of a stranger change nothing.
        friends.rights_changed(stranger(), SEE_ONLINE);
        assert!(!friends.is_friend(stranger()));
    }

    #[test]
    fn a_notice_says_which_friends_it_changed() {
        const NONE: [Uuid; 0] = [];
        let mut friends = Friends::new(&[(jane(), SEE_ONLINE), (john(), 0), (ann(), SEE_ONLINE)]);
        // A friend that comes online.
        assert_eq!(friends.online(&[jane()]), [jane()]);
        // One that is online already.
        assert_eq!(friends.online(&[jane()]), NONE);
        // A stranger, and a friend that hides its status.
        assert_eq!(friends.online(&[stranger()]), NONE);
        assert_eq!(friends.online(&[john()]), NONE);
        assert_eq!(friends.status(john()), Some(Status::Unknown));
        // Several in one notice, in its order, each once.
        assert_eq!(friends.online(&[ann(), jane(), stranger(), ann()]), [ann()]);
        // Going offline: only those that counted as online.
        assert_eq!(friends.offline(&[jane(), john(), stranger()]), [jane()]);
        assert_eq!(friends.offline(&[jane()]), NONE);
        assert_eq!(friends.offline(&[ann()]), [ann()]);
        assert_eq!(friends.online(&[]), NONE);
    }
}
