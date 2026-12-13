//! A stand-in for the grid as commands see it, which writes down what it
//! is asked to do: for the tests of the commands and of the bot.

use super::*;

#[derive(Debug, PartialEq)]
pub enum Call {
    Say(i32, u8, String),
    Im(Uuid, String),
    /// An instant message sent as an automatic response: a handler's, the
    /// operator's with `--type autoresponse`, or RLV's.
    AutoIm(Uuid, String),
    Find(Uuid, String),
    Stand,
    SitGround,
    Sit(Uuid),
    Teleport(String, Vector3),
    TeleportTo(u64, Vector3),
    RequestTp(Uuid, String),
    OfferTp(Uuid, String),
    AcceptTp(Uuid),
    Landmark(Uuid),
    Touch(Uuid),
    /// An attach of this item to this point; 0 is the simulator's choice.
    Attach(Item, u8),
    Detach(Uuid),
    Animate(Uuid, bool),
    Sound(Uuid),
    /// A question about who owns this object.
    OwnerOf(Uuid),
    /// A grant of these permission bits to this object's script.
    Grant(Uuid, Uuid, i32),
    /// An answer to the dialog of this object on this channel: the
    /// button's place and its label.
    AnswerDialog(Uuid, i32, i32, String),
    /// An accepted inventory offer: whom it is answered to, whether an
    /// object gave, the transaction and the folder.
    AcceptInventory(Uuid, bool, Uuid, Uuid),
    /// An inventory offer turned down: the same, with the Trash.
    DeclineInventory(Uuid, bool, Uuid, Uuid),
    /// A move to the Trash: what, whether it is a folder, and the Trash.
    Trash(Uuid, bool, Uuid),
    /// A declined teleport offer: whose, and the lure.
    DeclineTp(Uuid, Uuid),
    /// An answered friendship offer: whose, the transaction, the
    /// folder for calling cards, and whether it was accepted.
    AnswerFriendship(Uuid, Uuid, Uuid, bool),
    /// An offer of friendship: to whom, the folder and the text.
    OfferFriendship(Uuid, Uuid, String),
    /// An inventory offer: to whom, and the item.
    Give(Uuid, Item),
    /// A question about what this experience is called.
    Experience(Uuid),
    /// A look for an object the simulator has not described.
    LookFor(Uuid),
    /// A `scan` made ready, with the distance it named.
    Reach(Option<f32>),
    /// A question about the properties of these objects.
    Properties(Vec<u32>),
    /// A question about the profile of this avatar.
    Profile(Uuid),
    /// A payment: to whom, how much, the transaction type and the
    /// description.
    Pay(Uuid, i32, i32, String),
    /// A question about what this object offers to be paid.
    PayPrice(Uuid),
    /// `ActivateGroup` with this group, nil for none.
    Activate(Uuid),
    /// An invitation into this group of this avatar.
    Invite(Uuid, Uuid),
    /// A question about this group's profile.
    GroupProfile(Uuid),
    /// A search of the directory for groups: the query and the text.
    FindGroup(Uuid, String),
    /// `JoinGroupRequest` for this group.
    Join(Uuid),
    /// `LeaveGroupRequest` for this group.
    Leave(Uuid),
    /// `AgentDataUpdateRequest`, asking for the avatar's groups.
    AskGroups,
    /// The answer to an invitation into this group: its id and whether
    /// it accepts.
    Answer(Uuid, Uuid, bool),
    /// The start of this group's chat session.
    StartSession(Uuid),
    /// A line said in this group.
    GroupChat(Uuid, String),
    /// This group's session taken up.
    TakeUp(Uuid),
}

pub struct FakeGrid {
    pub calls: Vec<Call>,
    pub offline: bool,
    pub position: Option<Vector3>,
    /// What `touch` answers.
    pub touch: Result<Touch, String>,
    /// Where each touch was to land, in the order they were made.
    pub clicks: Vec<Click>,
    /// The inventory jobs handed over: id, deadline and what.
    pub jobs: Vec<(u64, Instant, What)>,
    /// The simulator has no inventory service.
    pub no_inventory: bool,
    /// The grid makes the avatar's appearance.
    pub outfit: bool,
    /// What is attached to the avatar.
    pub attached: Vec<(Uuid, u8)>,
    /// The simulator has not said yet which services it has.
    pub settling: bool,
    /// The attachments on the avatar by their prims, with the item
    /// each was made from.
    pub worn: Vec<(Uuid, Uuid)>,
    /// The RLV restrictions that are kept.
    pub kept: Restrictions,
    /// RLV is off: none of them is in force.
    pub rlv_off: bool,
    pub sitting: Sitting,
    /// What the simulator has described, object by object.
    pub things: Vec<(Uuid, Thing)>,
    /// What `look_for` answers for an object not in `things`.
    pub look: Result<Look, String>,
    /// How far the object scan reaches.
    pub reach: f32,
    /// The prims the simulator has described.
    pub sightings: Vec<Sighting>,
    /// When the surroundings count as all described; long ago when
    /// left out.
    pub settled_at: Option<Instant>,
    /// The bot's own avatar.
    pub own: Uuid,
    /// The other avatars in the region.
    pub avatars: Vec<Seen>,
    /// The simulator has said who is in the region. A teleport begun
    /// makes it false: the test sets it again once the avatar has arrived
    /// and the simulator has listed the avatars there.
    pub avatars_known: bool,
    pub friends: Friends,
    /// The objects the simulator has described as far as payments go:
    /// the object, its root, and whether it takes money.
    pub money: Vec<(Uuid, Uuid, bool)>,
    /// The simulator has no service for taking chat sessions up.
    pub no_chat_sessions: bool,
    /// The simulator has no service that names experiences.
    pub no_experiences: bool,
}

impl Default for FakeGrid {
    fn default() -> FakeGrid {
        let position = Some([10.0, 20.0, 30.0]);
        FakeGrid {
            calls: Vec::new(),
            offline: false,
            position,
            touch: Ok(Touch::Sent),
            clicks: Vec::new(),
            jobs: Vec::new(),
            no_inventory: false,
            outfit: false,
            attached: Vec::new(),
            settling: false,
            worn: Vec::new(),
            kept: Restrictions::default(),
            rlv_off: false,
            sitting: Sitting::No,
            things: Vec::new(),
            look: Ok(Look::Waiting),
            reach: 32.0,
            sightings: Vec::new(),
            settled_at: None,
            own: Uuid::from_bytes([0xB0; 16]),
            avatars: Vec::new(),
            avatars_known: true,
            friends: Friends::default(),
            money: Vec::new(),
            no_chat_sessions: false,
            no_experiences: false,
        }
    }
}

impl FakeGrid {
    fn check(&self) -> Result<(), String> {
        if self.offline {
            Err(NOT_CONNECTED.to_string())
        } else {
            Ok(())
        }
    }

    /// The simulator's notice that these avatars came online, as a
    /// session takes it: what a session raises for it.
    pub fn notice_online(&mut self, ids: &[Uuid]) -> Vec<russel_protocol::session::SessionEvent> {
        self.friends
            .online(ids)
            .into_iter()
            .map(russel_protocol::session::SessionEvent::FriendOnline)
            .collect()
    }

    /// The notice that these avatars went offline, likewise.
    pub fn notice_offline(&mut self, ids: &[Uuid]) -> Vec<russel_protocol::session::SessionEvent> {
        self.friends
            .offline(ids)
            .into_iter()
            .map(russel_protocol::session::SessionEvent::FriendOffline)
            .collect()
    }
}

impl Grid for FakeGrid {
    fn reach(&mut self, distance: Option<f32>, _: Instant) -> Result<f32, String> {
        self.check()?;
        self.calls.push(Call::Reach(distance));
        if let Some(distance) = distance {
            self.reach = self.reach.max(distance);
        }
        Ok(distance.unwrap_or(self.reach))
    }
    fn sightings(&self) -> Vec<Sighting> {
        self.sightings.clone()
    }
    fn ask_properties(&mut self, local_ids: &[u32], _: Instant) {
        if !local_ids.is_empty() {
            self.calls.push(Call::Properties(local_ids.to_vec()));
        }
    }
    fn settled_at(&self) -> Instant {
        self.settled_at.unwrap_or_else(|| Instant::now() - Duration::from_secs(60))
    }
    fn present(&self) -> Result<(), String> {
        self.check()
    }
    fn own_id(&self) -> Uuid {
        self.own
    }
    fn avatars(&self) -> Vec<Seen> {
        self.avatars.clone()
    }
    fn avatars_known(&self) -> bool {
        self.avatars_known
    }
    fn friends(&self) -> &Friends {
        &self.friends
    }
    fn ask_profile(&mut self, avatar: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Profile(avatar));
        Ok(())
    }
    fn say(&mut self, channel: i32, chat_type: u8, text: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Say(channel, chat_type, text.to_string()));
        Ok(())
    }
    fn instant_message(&mut self, to: Uuid, text: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Im(to, text.to_string()));
        Ok(())
    }
    fn autoresponse(&mut self, to: Uuid, text: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::AutoIm(to, text.to_string()));
        Ok(())
    }
    fn find_avatar(&mut self, query: Uuid, name: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Find(query, name.to_string()));
        Ok(())
    }
    fn stand(&mut self, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Stand);
        Ok(())
    }
    fn sit_ground(&mut self, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::SitGround);
        Ok(())
    }
    fn sit(&mut self, object: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Sit(object));
        Ok(())
    }
    fn teleport(&mut self, region: &str, position: Vector3, _: Instant) -> Result<(), String> {
        self.check()?;
        // The avatar is on its way out of the region: what the simulator
        // listed of its avatars is not read, as on a session.
        self.avatars_known = false;
        self.calls.push(Call::Teleport(region.to_string(), position));
        Ok(())
    }
    fn teleport_to(&mut self, handle: u64, position: Vector3, _: Instant) -> Result<(), String> {
        self.check()?;
        // The avatar is on its way out of the region: what the simulator
        // listed of its avatars is not read, as on a session.
        self.avatars_known = false;
        self.calls.push(Call::TeleportTo(handle, position));
        Ok(())
    }
    fn region(&self) -> Option<String> {
        (!self.offline).then(|| "Home".to_string())
    }
    fn position(&self) -> Option<Vector3> {
        self.position
    }
    fn request_teleport(&mut self, to: Uuid, message: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::RequestTp(to, message.to_string()));
        Ok(())
    }
    fn offer_teleport(&mut self, to: Uuid, message: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::OfferTp(to, message.to_string()));
        Ok(())
    }
    fn accept_teleport(&mut self, lure: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        // The avatar is on its way out of the region: what the simulator
        // listed of its avatars is not read, as on a session.
        self.avatars_known = false;
        self.calls.push(Call::AcceptTp(lure));
        Ok(())
    }
    fn teleport_landmark(&mut self, asset: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        // The avatar is on its way out of the region: what the simulator
        // listed of its avatars is not read, as on a session.
        self.avatars_known = false;
        self.calls.push(Call::Landmark(asset));
        Ok(())
    }
    fn touch(&mut self, object: Uuid, click: Click, _: Instant) -> Result<Touch, String> {
        self.check()?;
        self.calls.push(Call::Touch(object));
        self.clicks.push(click);
        self.touch.clone()
    }
    fn inventory(&mut self, id: u64, deadline: Instant, what: What) -> Result<(), String> {
        self.check()?;
        if self.no_inventory {
            return Err(inventory::NO_SERVICE.to_string());
        }
        self.jobs.push((id, deadline, what));
        Ok(())
    }
    fn outfit_service(&self) -> bool {
        self.outfit
    }
    fn ready(&self) -> bool {
        !self.offline && !self.settling
    }
    fn attached(&self) -> Vec<(Uuid, u8)> {
        self.attached.clone()
    }
    fn attached_item(&self, object: Uuid) -> Option<Uuid> {
        self.worn.iter().find(|(prim, _)| *prim == object).map(|(_, item)| *item)
    }
    fn attach(&mut self, item: &Item, point: u8, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Attach(item.clone(), point));
        Ok(())
    }
    fn detach(&mut self, item: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Detach(item));
        Ok(())
    }
    fn animate(&mut self, animation: Uuid, start: bool, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Animate(animation, start));
        Ok(())
    }
    fn object_owner(&mut self, object: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::OwnerOf(object));
        Ok(())
    }
    fn grant_permissions(&mut self, object: Uuid, item: Uuid, permissions: i32, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Grant(object, item, permissions));
        Ok(())
    }
    fn answer_dialog(&mut self, object: Uuid, channel: i32, index: i32, label: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::AnswerDialog(object, channel, index, label.to_string()));
        Ok(())
    }
    fn accept_inventory(&mut self, to: Uuid, from_object: bool, transaction: Uuid, folder: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::AcceptInventory(to, from_object, transaction, folder));
        Ok(())
    }
    fn decline_inventory(&mut self, to: Uuid, from_object: bool, transaction: Uuid, trash: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::DeclineInventory(to, from_object, transaction, trash));
        Ok(())
    }
    fn trash(&mut self, id: Uuid, is_folder: bool, trash: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Trash(id, is_folder, trash));
        Ok(())
    }
    fn decline_teleport(&mut self, to: Uuid, lure: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::DeclineTp(to, lure));
        Ok(())
    }
    fn answer_friendship(&mut self, from: Uuid, transaction: Uuid, folder: Uuid, accept: bool, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::AnswerFriendship(from, transaction, folder, accept));
        if accept {
            self.friends.accepted(from);
        }
        Ok(())
    }
    fn offer_friendship(&mut self, to: Uuid, folder: Uuid, text: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::OfferFriendship(to, folder, text.to_string()));
        Ok(())
    }
    fn give_item(&mut self, to: Uuid, item: &Item, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Give(to, item.clone()));
        Ok(())
    }
    fn ask_experience(&mut self, experience: Uuid) -> Result<(), String> {
        self.check()?;
        if self.no_experiences {
            return Err("the simulator has no service that names experiences".to_string());
        }
        self.calls.push(Call::Experience(experience));
        Ok(())
    }
    fn play_sound(&mut self, sound: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Sound(sound));
        Ok(())
    }
    fn restrictions(&self) -> Option<&Restrictions> {
        (!self.rlv_off).then_some(&self.kept)
    }
    fn sitting(&self) -> Sitting {
        self.sitting
    }
    /// What `things` says; else a prim in the world among the sightings,
    /// which the simulator has described as a session would know it.
    fn thing(&self, object: Uuid) -> Thing {
        if let Some((_, thing)) = self.things.iter().find(|(id, _)| *id == object) {
            return thing.clone();
        }
        match self.sightings.iter().find(|seen| seen.object == object && !seen.attachment) {
            Some(seen) => Thing {
                placement: Placement::InWorld,
                prims: vec![object],
                distance: Some(seen.distance),
            },
            None => Thing::unknown(object),
        }
    }
    fn attachment_prims(&self, item: Uuid) -> Vec<Uuid> {
        self.worn.iter().filter(|(_, of)| *of == item).map(|(prim, _)| *prim).collect()
    }
    /// From the sightings: a prim not among them is one the simulator has
    /// not described.
    fn prim_names(&self, prims: &[Uuid]) -> Vec<(Uuid, Option<u32>, Option<String>)> {
        let named = |prim: &Uuid| {
            let seen = self.sightings.iter().find(|seen| seen.object == *prim);
            let name = seen
                .and_then(|seen| seen.properties.as_ref())
                .map(|properties| properties.name.clone());
            (*prim, seen.map(|seen| seen.local_id), name)
        };
        prims.iter().map(named).collect()
    }
    fn look_for(&mut self, object: Uuid, _: Instant) -> Result<Look, String> {
        self.check()?;
        self.calls.push(Call::LookFor(object));
        match self.things.iter().any(|(id, _)| *id == object) {
            true => Ok(Look::Known),
            false => self.look.clone(),
        }
    }
    fn unknown_object(&self, object: Uuid) -> String {
        format!("object {object} is not known to the bot")
    }
    fn pay(&mut self, dest: Uuid, amount: i32, kind: i32, description: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Pay(dest, amount, kind, description.to_string()));
        Ok(())
    }
    fn activate_group(&mut self, group: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Activate(group));
        Ok(())
    }
    fn invite_to_group(&mut self, group: Uuid, avatar: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Invite(group, avatar));
        Ok(())
    }
    fn ask_group_profile(&mut self, group: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::GroupProfile(group));
        Ok(())
    }
    fn find_group(&mut self, query: Uuid, text: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::FindGroup(query, text.to_string()));
        Ok(())
    }
    fn join_group(&mut self, group: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Join(group));
        Ok(())
    }
    fn leave_group(&mut self, group: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Leave(group));
        Ok(())
    }
    fn ask_groups(&mut self, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::AskGroups);
        Ok(())
    }
    fn answer_invitation(&mut self, group: Uuid, id: Uuid, accept: bool, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::Answer(group, id, accept));
        Ok(())
    }
    fn start_group_session(&mut self, group: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::StartSession(group));
        Ok(())
    }
    fn group_chat(&mut self, group: Uuid, text: &str, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::GroupChat(group, text.to_string()));
        Ok(())
    }
    fn take_up_session(&mut self, group: Uuid) -> bool {
        if self.no_chat_sessions {
            return false;
        }
        self.calls.push(Call::TakeUp(group));
        true
    }
    fn request_pay_price(&mut self, object: Uuid, _: Instant) -> Result<(), String> {
        self.check()?;
        self.calls.push(Call::PayPrice(object));
        Ok(())
    }
    fn money_target(&self, object: Uuid) -> Option<(Uuid, bool)> {
        self.money
            .iter()
            .find(|(id, _, _)| *id == object)
            .map(|(_, root, takes)| (*root, *takes))
    }
}
