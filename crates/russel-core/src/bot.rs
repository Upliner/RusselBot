//! The bot: what it holds of its avatar's session, the commands it
//! carries out, the handlers it hands its events to and asks what to do
//! next, and the main loop that keeps the avatar logged in. Where the
//! avatar is held once it is logged in is a handler's business; the bot
//! is told what is held by the `placement` events that handler raises.

use crate::autoreply;
use crate::commands::{self, Commands, Grid, SentIm};
use crate::config::{Config, PersistOverride, Place, RlvPersist};
use crate::control::{AutoreplyRequest, DialogRequest, GroupRequest, PayTo, PermsRequest, Request, Response, RlvRequest, XmppRequest};
use crate::event::Event;
use crate::handler::{self, Act, Handler, Job, Set, Standing};
use crate::module::{Asked, Change, Module, View};
use crate::msglog::{Channel, Logs, Recorded, Recorder};
use crate::payments::{self, Interface, Ledger};
#[cfg(any(test, feature = "testing"))]
use crate::persist::World;
use crate::persist::{self, Location, Placement, SitState};
use crate::reconciler::{self, Decision, Reconciler};
use crate::rlv::{self, Check, Command, Issuer, Limits, OwnStep, Restrictions, Rlv, Sitting, Step, Verdict};
use crate::rt::{self, Task};
use crate::{avatars, dialogs, ding, events, friends, grouplog, lookups, profile, scan, startup, txlog};
use crate::{debug, info};
use russel_protocol::login::{self, Outcome};
use russel_protocol::names::{self, Lookup, Search};
use russel_protocol::net::{NetEvent, RealNet, Sink};
use russel_protocol::session::{self, Seat, Session, SessionEvent, Touch};
use russel_protocol::udp::messages::{FoundGroup, Vector3};
use russel_protocol::{caps, escape, inventory, udp};
use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// What RLV viewers answer an instant message `recvim` hides with
/// (RLVa's `blocked_recvim_remote`).
pub const RLV_RECVIM_REPLY: &str =
    "The Resident you messaged is currently prevented from reading your instant messages at the moment, please try again later.";

pub const EXIT_OK: i32 = 0;
pub const EXIT_FATAL: i32 = 1;

const LOGIN_HTTP_TIMEOUT: Duration = Duration::from_secs(30);
/// Upper bound on one wait in the main loop when nothing is scheduled.
const IDLE_WAIT: Duration = Duration::from_secs(60);

fn seconds(delay: Duration) -> String {
    format!("{} s", delay.as_secs())
}

/// A ding that waits for the player's word.
struct WaitingDing {
    origin: commands::Origin,
    /// The handler whose ding it is.
    handler: Option<String>,
    file: String,
    sinks: Vec<ding::Sink>,
    reply: Sender<Response>,
}

pub struct Bot {
    config: Config,
    reconciler: Reconciler,
    session: Option<Session<RealNet>>,
    events: Sender<Event>,
    http: ureq::Agent,
    /// Circuit generations are unique for the life of the process, so events
    /// from a dropped session can never be mistaken for the current one's.
    next_generation: u64,
    stopping: bool,
    /// Chat and instant messages waiting for their names.
    recorder: Recorder,
    logs: Logs,
    name_lookups: Sender<Lookup>,
    /// The current simulator's display-name service: not heard of yet
    /// (`None`), absent (`Some(None)`) or its URL.
    names_url: Option<Option<String>>,
    /// Commands from the control socket.
    commands: Commands,
    /// The avatar search and profile services.
    lookups: Lookups,
    /// The placement that is held, as far as the bot has been told: what
    /// the config describes, until the handler that holds the placement
    /// raises a `placement` event. A login asks for its location, and
    /// `status` shows it.
    placement: Placement,
    /// The placement mode likewise: the avatar stays where commands put
    /// it.
    manual: bool,
    /// The startup script, and how far it has got.
    script: startup::Script,
    /// The rest of the startup script while it runs, as a task.
    script_task: Option<Task>,
    script_mail: rt::Mailbox<ForBot>,
    /// A command of the script stopped the bot with this status.
    script_exit: Option<i32>,
    /// What inventory commands need of the grid.
    inventory: Inventory,
    /// RLV: whether it is on, whether a forced movement is followed, and
    /// the restrictions that are kept.
    rlv: Rlv,
    /// The modules the bot was started with, such as the XMPP gateway
    /// and the web interface, in the order they are told things.
    modules: Vec<Box<dyn Module>>,
    /// What plays a ding on this machine, when the program has one.
    player: Option<Box<dyn ding::Player>>,
    /// The dings that wait for the player's word, by number.
    dings: HashMap<u64, WaitingDing>,
    ding_ids: u64,
    /// How long a ding waits for the player's word.
    player_deadline: Duration,
    /// The handlers the bot was made with: what it does by itself when
    /// an event fires, in the order they are handed events and asked for
    /// commands.
    handlers: Set,
    /// The lines the handlers wrote to the operator log.
    #[cfg(any(test, feature = "testing"))]
    handler_lines: Vec<String>,
    /// What happened to the dialogs since the modules were last told, in
    /// the order it happened: the handlers have had each as an event.
    dialog_events: Vec<dialogs::Event>,
    /// The avatar's state as it was when the bot last looked: what the
    /// `state` event carries as `old` the next time it fires.
    state: Option<events::AvatarState>,
    /// The avatars in the region as the bot last knew them since its avatar
    /// entered it: what `avatar:arrived` and `avatar:left` are read off.
    /// `None` until the first list of a stay, which fires nothing.
    around: Option<Vec<Uuid>>,
    /// A teleport inside the region has arrived, and the simulator has
    /// not reported the avatar since: it stands where it arrived, whatever
    /// its last report said of a seat.
    landed: bool,
    /// The next arrival in a region is the first after a login: it fires
    /// `session:login` before `region:entered`.
    logging_in: bool,
    /// The last `sit` event the bot fired was `sit:seated`: the avatar
    /// counts as seated on an object, and `Standing` fires `sit:stood`.
    seated: bool,
    /// The items the bot fired `attachment:attached` for and no
    /// `attachment:detached` since: what the avatar wears, from region to
    /// region, for as long as the session lasts.
    worn: BTreeSet<Uuid>,
    /// The `attachments_restored` event of this session's login, once it
    /// fired: a handler enabled after it is handed it.
    outfit_event: Option<events::AttachmentsRestored>,
    /// The avatar's state as the handlers are shown it while the bot
    /// calls them: as it is at that moment, and none while the avatar is
    /// on its way out of its region.
    sight: Option<events::AvatarState>,
    /// The balance has been asked for since the last login.
    balance_asked: bool,
    /// The avatar the last successful login was for: none before the
    /// first one, and kept when a session ends.
    me: Option<Uuid>,
    /// The lookups the handlers had the bot make (`Act::Lookup`).
    wanted: lookups::Table,
    /// The searches for avatars the lookups of a name wait for: the query
    /// and the name.
    name_searches: Vec<(Uuid, events::AvatarName)>,
    /// The searches for groups the lookups of a group's name wait for.
    group_searches: Vec<GroupSearch>,
    /// How many searches for groups the bot has made, for their queries.
    group_queries: u128,
    /// What the lookups of the objects nearby have made of the stay in
    /// the region, and those under way.
    objects: ObjectsHere,
    /// What the grid told the bot in this session of the owners of
    /// objects and the names of groups and experiences: later events are
    /// ready with it.
    told: events::Told,
    /// Stands in for a session's view of the world, which tests have none of.
    #[cfg(any(test, feature = "testing"))]
    world: Option<Box<dyn World>>,
    /// Stands in for the session where commands use the grid, in tests.
    #[cfg(any(test, feature = "testing"))]
    grid: Option<commands::testing::FakeGrid>,
}

/// The way to the avatar's inventory: the worker, and what the login and
/// the current simulator said about where it is.
struct Inventory {
    jobs: Sender<inventory::Job>,
    /// The current simulator's inventory services: not heard of yet
    /// (`None`), or as far as it has them.
    urls: Option<caps::InventoryUrls>,
    /// The folder at the top of My Inventory, from the login.
    root: Option<Uuid>,
    /// The avatar, whose inventory it is.
    agent: Uuid,
    /// The circuit `urls` belong to.
    generation: Option<u64>,
}

/// The workers that ask the grid about avatars over HTTP, and where the
/// current simulator answers.
struct Lookups {
    avatar_searches: Sender<Search>,
    /// The current simulator's avatar search service, if it has one.
    search_url: Option<String>,
    profiles: Sender<profile::Fetch>,
    /// The current simulator's profile service, if it has one.
    profile_url: Option<String>,
    /// The worker that takes chat sessions up.
    take_up: Sender<caps::TakeUp>,
    /// The current simulator's chat-session service, if it has one.
    chat_sessions_url: Option<String>,
    /// The worker that asks what experiences are called.
    experiences: Sender<caps::ExperienceLookup>,
    /// The current simulator's service that names experiences, if it has
    /// one.
    experience_url: Option<String>,
}

/// The session as commands see it. A simulator with an avatar search or
/// profile service is asked there, as viewers do; the older simulator
/// messages are for the ones without.
struct Live<'a> {
    session: &'a mut Session<RealNet>,
    lookups: &'a Lookups,
    inventory: &'a Inventory,
    rlv: &'a Rlv,
}

/// Whether, and on what, the avatar sits, as far as the session knows: a
/// ground sit only when the bot sent it.
fn sitting(session: &Session<RealNet>) -> Sitting {
    match session.seat() {
        Seat::Object(_) | Seat::Other => Sitting::Object,
        _ if session.on_ground() => Sitting::Ground,
        _ => Sitting::No,
    }
}

impl Grid for Live<'_> {
    fn activate_group(&mut self, group: Uuid, now: Instant) -> Result<(), String> {
        self.session.activate_group(group, now)
    }
    fn invite_to_group(&mut self, group: Uuid, avatar: Uuid, now: Instant) -> Result<(), String> {
        self.session.invite_to_group(group, avatar, now)
    }
    fn ask_group_profile(&mut self, group: Uuid, now: Instant) -> Result<(), String> {
        self.session.ask_group_profile(group, now)
    }
    fn find_group(&mut self, query: Uuid, text: &str, now: Instant) -> Result<(), String> {
        self.session.find_group(query, text, now)
    }
    fn join_group(&mut self, group: Uuid, now: Instant) -> Result<(), String> {
        self.session.join_group(group, now)
    }
    fn leave_group(&mut self, group: Uuid, now: Instant) -> Result<(), String> {
        self.session.leave_group(group, now)
    }
    fn ask_groups(&mut self, now: Instant) -> Result<(), String> {
        self.session.ask_groups(now)
    }
    fn answer_invitation(&mut self, group: Uuid, id: Uuid, accept: bool, now: Instant) -> Result<(), String> {
        self.session.answer_invitation(group, id, accept, now)
    }
    fn start_group_session(&mut self, group: Uuid, now: Instant) -> Result<(), String> {
        self.session.start_group_session(group, now)
    }
    fn group_chat(&mut self, group: Uuid, text: &str, now: Instant) -> Result<(), String> {
        self.session.group_chat(group, text, now)
    }
    fn take_up_session(&mut self, group: Uuid) -> bool {
        match &self.lookups.chat_sessions_url {
            Some(url) => {
                let take_up = caps::TakeUp {
                    url: url.clone(),
                    session: group,
                };
                // The worker lives as long as the bot.
                let _ = self.lookups.take_up.send(take_up);
                true
            }
            None => false,
        }
    }
    fn pay(&mut self, dest: Uuid, amount: i32, kind: i32, description: &str, now: Instant) -> Result<(), String> {
        self.session.pay(dest, amount, kind, description, now)
    }
    fn request_pay_price(&mut self, object: Uuid, now: Instant) -> Result<(), String> {
        self.session.request_pay_price(object, now)
    }
    fn money_target(&self, object: Uuid) -> Option<(Uuid, bool)> {
        self.session.money_target(object)
    }
    fn reach(&mut self, distance: Option<f32>, now: Instant) -> Result<f32, String> {
        self.session.reach(distance, now)
    }
    fn present(&self) -> Result<(), String> {
        self.session.present()
    }
    fn own_id(&self) -> Uuid {
        self.session.agent_id()
    }
    fn avatars(&self) -> Vec<avatars::Seen> {
        self.session.avatars()
    }
    fn avatars_known(&self) -> bool {
        self.session.avatars_known()
    }
    fn friends(&self) -> &friends::Friends {
        self.session.friends()
    }
    fn ask_profile(&mut self, avatar: Uuid, now: Instant) -> Result<(), String> {
        let Some(url) = &self.lookups.profile_url else {
            return self.session.request_profile(avatar, now);
        };
        self.session.present()?;
        let fetch = profile::Fetch {
            url: url.clone(),
            id: avatar,
        };
        self.lookups
            .profiles
            .send(fetch)
            .map_err(|_| "the profile service is not running".to_string())
    }
    fn sightings(&self) -> Vec<scan::Sighting> {
        self.session.sightings()
    }
    fn ask_properties(&mut self, local_ids: &[u32], now: Instant) {
        self.session.ask_properties(local_ids, now);
    }
    fn settled_at(&self) -> Instant {
        self.session.settled_at()
    }
    fn restrictions(&self) -> Option<&Restrictions> {
        self.rlv.in_force()
    }
    fn sitting(&self) -> Sitting {
        sitting(self.session)
    }
    fn thing(&self, object: Uuid) -> session::Thing {
        self.session.thing(object)
    }
    fn attachment_prims(&self, item: Uuid) -> Vec<Uuid> {
        self.session.attachment_prims(item)
    }
    fn prim_names(&self, prims: &[Uuid]) -> Vec<(Uuid, Option<u32>, Option<String>)> {
        self.session.prim_names(prims)
    }
    fn look_for(&mut self, object: Uuid, now: Instant) -> Result<session::Look, String> {
        self.session.look_for(object, now)
    }
    fn unknown_object(&self, object: Uuid) -> String {
        self.session.unknown_object(object)
    }
    fn say(&mut self, channel: i32, chat_type: u8, text: &str, now: Instant) -> Result<(), String> {
        self.session.say(channel, chat_type, text, now)
    }
    fn instant_message(&mut self, to: Uuid, text: &str, now: Instant) -> Result<(), String> {
        self.session.instant_message(to, text, now)
    }
    fn autoresponse(&mut self, to: Uuid, text: &str, now: Instant) -> Result<(), String> {
        self.session.autoresponse(to, text, now)
    }
    fn find_avatar(&mut self, query: Uuid, name: &str, now: Instant) -> Result<(), String> {
        let Some(url) = &self.lookups.search_url else {
            return self.session.find_avatar(query, name, now);
        };
        self.session.present()?;
        let search = Search {
            url: url.to_string(),
            query,
            name: name.to_string(),
        };
        self.lookups
            .avatar_searches
            .send(search)
            .map_err(|_| "the avatar search is not running".to_string())
    }
    fn stand(&mut self, now: Instant) -> Result<(), String> {
        self.session.stand(now)
    }
    fn sit_ground(&mut self, now: Instant) -> Result<(), String> {
        self.session.sit_ground(now)
    }
    fn sit(&mut self, object: Uuid, now: Instant) -> Result<(), String> {
        self.session.present()?;
        self.session.start_sit(object, now);
        Ok(())
    }
    fn teleport(&mut self, region: &str, position: Vector3, now: Instant) -> Result<(), String> {
        self.session.present()?;
        self.session.start_teleport(region, position, now);
        Ok(())
    }
    fn teleport_to(&mut self, handle: u64, position: Vector3, now: Instant) -> Result<(), String> {
        self.session.present()?;
        self.session.start_teleport_to(handle, position, now);
        Ok(())
    }
    fn region(&self) -> Option<String> {
        self.session.region().map(str::to_string)
    }
    fn position(&self) -> Option<Vector3> {
        self.session.position()
    }
    fn request_teleport(&mut self, to: Uuid, message: &str, now: Instant) -> Result<(), String> {
        self.session.request_teleport(to, message, now)
    }
    fn offer_teleport(&mut self, to: Uuid, message: &str, now: Instant) -> Result<(), String> {
        self.session.offer_teleport(to, message, now)
    }
    fn accept_teleport(&mut self, lure: Uuid, now: Instant) -> Result<(), String> {
        self.session.accept_teleport(lure, now)
    }
    fn teleport_landmark(&mut self, asset: Uuid, now: Instant) -> Result<(), String> {
        self.session.teleport_landmark(asset, now)
    }
    fn touch(&mut self, object: Uuid, click: udp::messages::Click, now: Instant) -> Result<Touch, String> {
        self.session.touch(object, click, now)
    }
    fn inventory(&mut self, id: u64, deadline: Instant, what: inventory::What) -> Result<(), String> {
        self.session.present()?;
        let Some(urls) = &self.inventory.urls else {
            return Err("the simulator has not said yet whether it has an inventory service; try again in a moment".to_string());
        };
        let (Some(root), true) = (self.inventory.root, urls.descendents.is_some() && urls.items.is_some()) else {
            return Err(inventory::NO_SERVICE.to_string());
        };
        let job = inventory::Job {
            id,
            generation: self.session.generation(),
            urls: urls.clone(),
            owner: self.inventory.agent,
            root,
            deadline,
            what,
        };
        self.inventory
            .jobs
            .send(job)
            .map_err(|_| "the inventory worker is not running".to_string())
    }
    fn outfit_service(&self) -> bool {
        self.inventory.urls.as_ref().is_some_and(caps::InventoryUrls::outfit_service)
    }
    fn ready(&self) -> bool {
        self.session.present().is_ok() && self.inventory.urls.is_some()
    }
    fn attached(&self) -> Vec<(Uuid, u8)> {
        self.session.attached()
    }
    fn attached_item(&self, object: Uuid) -> Option<Uuid> {
        self.session.attached_item(object)
    }
    fn attach(&mut self, item: &inventory::Item, point: u8, now: Instant) -> Result<(), String> {
        let item = udp::messages::AttachItem {
            item_id: item.id,
            owner_id: if item.owner.is_nil() { self.inventory.agent } else { item.owner },
            flags: item.flags,
            group_mask: item.group_mask,
            everyone_mask: item.everyone_mask,
            next_owner_mask: item.next_owner_mask,
            name: item.name.clone(),
            description: item.description.clone(),
        };
        self.session.attach(&item, point, now)
    }
    fn detach(&mut self, item: Uuid, now: Instant) -> Result<(), String> {
        self.session.detach(item, now)
    }
    fn animate(&mut self, animation: Uuid, start: bool, now: Instant) -> Result<(), String> {
        self.session.animate(animation, start, now)
    }
    fn play_sound(&mut self, sound: Uuid, now: Instant) -> Result<(), String> {
        self.session.play_sound(sound, now)
    }
    fn object_owner(&mut self, object: Uuid, now: Instant) -> Result<(), String> {
        self.session.request_object_owner(object, now)
    }
    fn grant_permissions(&mut self, object: Uuid, item: Uuid, permissions: i32, now: Instant) -> Result<(), String> {
        self.session.grant_permissions(object, item, permissions, now)
    }
    fn answer_dialog(&mut self, object: Uuid, channel: i32, index: i32, label: &str, now: Instant) -> Result<(), String> {
        self.session.answer_dialog(object, channel, index, label, now)
    }
    fn accept_inventory(&mut self, to: Uuid, from_object: bool, transaction: Uuid, folder: Uuid, now: Instant) -> Result<(), String> {
        self.session.accept_inventory(to, from_object, transaction, folder, now)
    }
    fn decline_inventory(&mut self, to: Uuid, from_object: bool, transaction: Uuid, trash: Uuid, now: Instant) -> Result<(), String> {
        self.session.decline_inventory(to, from_object, transaction, trash, now)
    }
    fn trash(&mut self, id: Uuid, is_folder: bool, trash: Uuid, now: Instant) -> Result<(), String> {
        self.session.move_to_folder(id, is_folder, trash, now)
    }
    fn decline_teleport(&mut self, to: Uuid, lure: Uuid, now: Instant) -> Result<(), String> {
        self.session.decline_teleport(to, lure, now)
    }
    fn answer_friendship(&mut self, from: Uuid, transaction: Uuid, folder: Uuid, accept: bool, now: Instant) -> Result<(), String> {
        self.session.answer_friendship(from, transaction, folder, accept, now)
    }
    fn offer_friendship(&mut self, to: Uuid, folder: Uuid, text: &str, now: Instant) -> Result<(), String> {
        self.session.offer_friendship(to, folder, text, now)
    }
    fn give_item(&mut self, to: Uuid, item: &inventory::Item, now: Instant) -> Result<(), String> {
        let transaction = self.session.give_item(to, item.asset_type, item.id, &item.name, now)?;
        debug!("inventory offer {transaction} of {} sent to {to}", item.id);
        Ok(())
    }
    fn ask_experience(&mut self, experience: Uuid) -> Result<(), String> {
        let Some(url) = &self.lookups.experience_url else {
            return Err("the simulator has no service that names experiences".to_string());
        };
        let lookup = caps::ExperienceLookup {
            url: url.clone(),
            id: experience,
        };
        self.lookups
            .experiences
            .send(lookup)
            .map_err(|_| "the experience lookup is not running".to_string())
    }
}

/// The session, if there is one, for commands to act on.
fn live<'a>(session: &'a mut Option<Session<RealNet>>, lookups: &'a Lookups, inventory: &'a Inventory, rlv: &'a Rlv) -> Option<Live<'a>> {
    let session = session.as_mut()?;
    Some(Live {
        session,
        lookups,
        inventory,
        rlv,
    })
}

/// Calls the commands with the simulator they act on: the session, or,
/// in a test, the stand-in the bot was put on.
macro_rules! on_simulator {
    ($bot:expr, |$commands:ident, $grid:ident| $body:expr) => {{
        #[cfg(any(test, feature = "testing"))]
        let stand_in = $bot.grid.is_some();
        #[cfg(not(any(test, feature = "testing")))]
        let stand_in = false;
        if stand_in {
            #[cfg(any(test, feature = "testing"))]
            {
                let done = $bot.with_grid(|$commands, grid| {
                    let $grid = Some(grid);
                    $body
                });
                done.expect("a bot on a stand-in for the simulator")
            }
            #[cfg(not(any(test, feature = "testing")))]
            {
                unreachable!("a stand-in for the simulator outside a test")
            }
        } else {
            let mut live = live(&mut $bot.session, &$bot.lookups, &$bot.inventory, &$bot.rlv);
            let $commands = &mut $bot.commands;
            let $grid = live.as_mut();
            $body
        }
    }};
}

/// What the main loop should do after handling something.
pub enum Flow {
    Continue,
    Exit(i32),
}

impl Bot {
    /// The bot as it starts, with the modules and the handlers it is to
    /// have, each in the order given: nothing has touched the network
    /// yet.
    pub fn new(config: Config, logs: Logs, events: Sender<Event>, modules: Vec<Box<dyn Module>>, handlers: Vec<Box<dyn Handler>>) -> Bot {
        let mut commands = Commands::new(config.requesttp_timeout);
        commands.set_restore(config.restore_attachments);
        // The limit as far as the transactions file says comes with
        // `start_payments`.
        let ledger = config.payments.as_ref().map_or(Ledger::new(None, None), Ledger::from_config);
        commands.set_payments(config.payments.clone(), ledger);
        Bot {
            rlv: Rlv::new(config.rlv, config.rlv_persist, config.persist_override),
            #[cfg(any(test, feature = "testing"))]
            world: None,
            #[cfg(any(test, feature = "testing"))]
            grid: None,
            modules,
            player: None,
            dings: HashMap::new(),
            ding_ids: 0,
            player_deadline: ding::PLAYER_DEADLINE,
            state: None,
            around: None,
            landed: false,
            logging_in: true,
            seated: false,
            worn: BTreeSet::new(),
            outfit_event: None,
            sight: None,
            balance_asked: false,
            me: None,
            wanted: lookups::Table::default(),
            name_searches: Vec::new(),
            group_searches: Vec::new(),
            group_queries: 0,
            objects: ObjectsHere::default(),
            told: events::Told::default(),
            handlers: Set::new(handlers),
            #[cfg(any(test, feature = "testing"))]
            handler_lines: Vec::new(),
            dialog_events: Vec::new(),
            reconciler: Reconciler::new(),
            placement: Placement::of_config(&config),
            manual: false,
            script: startup::Script::new(config.startup.clone()),
            script_task: None,
            script_mail: rt::Mailbox::new(),
            script_exit: None,
            recorder: Recorder::default(),
            logs,
            name_lookups: names::spawn(Sink::channel(events.clone())),
            names_url: None,
            commands,
            lookups: Lookups {
                avatar_searches: names::spawn_search(Sink::channel(events.clone())),
                search_url: None,
                profiles: profile::spawn(Sink::channel(events.clone())),
                profile_url: None,
                take_up: caps::spawn_take_up(),
                chat_sessions_url: None,
                experiences: caps::spawn_experience_names(Sink::channel(events.clone())),
                experience_url: None,
            },
            inventory: Inventory {
                jobs: inventory::spawn(Sink::channel(events.clone())),
                urls: None,
                root: None,
                agent: Uuid::nil(),
                generation: None,
            },
            config,
            session: None,
            events,
            http: caps::http_agent(LOGIN_HTTP_TIMEOUT),
            next_generation: 1,
            stopping: false,
        }
    }

    /// Restores the limit from the transactions file read at startup,
    /// says how payments stand, and gives the pages the newest rows when
    /// the web interface may pay.
    pub fn start_payments(&mut self, back: &txlog::ReadBack, now: u64) {
        let (ledger, lines) = payments_start(&self.config, back, now);
        for line in lines {
            info!("{line}");
        }
        self.commands.set_payments(self.config.payments.clone(), ledger);
    }

    /// Starts the modules: before the first login, which may take a
    /// while, and after the head of the startup script.
    pub fn start_modules(&mut self) {
        for module in &mut self.modules {
            module.start();
        }
    }

    /// The config key the startup script is under, for messages about
    /// it.
    pub fn startup_key(&self) -> &'static str {
        self.config.startup_key()
    }

    /// Carries out the setting commands at the head of the startup
    /// script, before the bot contacts any server. They answer at once.
    /// One that is refused is a mistake in the config.
    pub fn startup_head(&mut self, now: Instant) -> Result<(), startup::ScriptError> {
        while let Some(line) = self.script.next_head() {
            operator_line(&format!("startup: line {}: {}", line.number, escape::escape(&line.text)));
            let (reply, answer) = mpsc::channel();
            // No setting command stops the bot.
            self.with_handlers(|handlers, _| handlers.in_script(true));
            let _ = self.control(line.request, reply, now);
            self.with_handlers(|handlers, _| handlers.in_script(false));
            let fail = |reason: String| startup::ScriptError { line: line.number, reason };
            match answer.try_recv() {
                Ok(Response::Ok(text)) => Bot::script_answered(line.number, text),
                Ok(Response::Error(reason)) => return Err(fail(reason)),
                Err(_) => return Err(fail("the command got no answer".to_string())),
            }
        }
        Ok(())
    }

    /// Writes the answer of a startup script command to the log.
    fn script_answered(line: usize, answer: Option<String>) {
        match answer {
            Some(text) => operator_line(&format!("startup: line {line} answered: {}", text.replace('\n', "; "))),
            None => operator_line(&format!("startup: line {line} done")),
        }
    }

    /// Goes on with the rest of the startup script once the avatar has
    /// been found in place: the task that carries it out is polled, and
    /// is begun when the rest is let run. Returns whether anything
    /// happened.
    fn startup_rest(&mut self) -> Result<bool, i32> {
        self.startup_rest_at(Instant::now())
    }

    /// `startup_rest` at the moment `now`.
    fn startup_rest_at(&mut self, now: Instant) -> Result<bool, i32> {
        if self.script_task.is_none() && self.script.running() && !self.stopping {
            self.script_task = Some(Task::new(script_rest(self.script_mail.cx())));
        }
        let mailbox = self.script_mail.clone();
        mailbox.set_clock(now);
        let mut task = self.script_task.take();
        let mut lent = ScriptLent { bot: self, now };
        let acted = mailbox.drive_one(&mut task, &mut lent);
        self.script_task = task;
        match self.script_exit.take() {
            Some(code) => Err(code),
            None => Ok(acted),
        }
    }

    /// The next command of the running rest, written to the log; none
    /// when the bot is stopping or the script is done.
    fn next_script_line(&mut self) -> Option<startup::Line> {
        if self.stopping {
            // A `quit` of its own, or the operator's.
            if self.script.running() {
                self.script.stop();
            }
            return None;
        }
        let was_running = self.script.running();
        let Some(line) = self.script.next_rest() else {
            if was_running && !self.script.running() {
                operator_line("startup: the script is done");
            }
            self.with_handlers(|handlers, _| handlers.script_ended());
            return None;
        };
        operator_line(&format!("startup: line {}: {}", line.number, escape::escape(&line.text)));
        Some(line)
    }

    /// A command of the rest has been answered. A refusal ends the
    /// script; whether it goes on.
    fn script_line_ended(&mut self, line: usize, outcome: Result<Option<String>, String>) -> bool {
        match outcome {
            Ok(answer) => {
                Bot::script_answered(line, answer);
                true
            }
            Err(reason) => {
                let after = match self.script.stop() {
                    0 => "it was the last command of the startup script".to_string(),
                    left => format!(
                        "the startup script stops here: {} after it will not be carried out",
                        startup::commands(left)
                    ),
                };
                operator_line(&format!("startup: line {line} refused: {reason}; {after}"));
                self.with_handlers(|handlers, _| handlers.script_ended());
                false
            }
        }
    }

    /// Gives up the rest of the startup script when it still waits for
    /// the avatar to be in place: the operator, or what moved the avatar,
    /// has taken over, as with the config's `persist`.
    fn give_up_script(&mut self, why: &str) {
        if let Some((first, left)) = self.script.give_up() {
            operator_line(&format!(
                "startup: {why}; {} of the startup script, from line {first} on, will not be carried out",
                startup::commands(left)
            ));
        }
    }

    fn login(&mut self, start: login::Start) {
        let cfg = &self.config;
        let held = self.placement.location.as_ref();
        info!(
            "logging in as {} {} at {} (start: {})",
            cfg.first_name,
            cfg.last_name,
            cfg.login_url,
            login::start_location(start, held)
        );
        let outcome = login::login(&self.http, &cfg.credentials(), start, held);
        let now = Instant::now();
        match outcome {
            Outcome::Success(info) => {
                info!(
                    "login accepted; connecting to simulator {} with circuit code {}",
                    info.sim_addr, info.circuit_code
                );
                self.reconciler.login_accepted();
                self.inventory.root = info.inventory_root;
                if info.inventory_root.is_none() {
                    debug!("the login gave no inventory root folder");
                }
                let net = RealNet::new(Sink::channel(self.events.clone()));
                let name = format!("{} {}", cfg.first_name, cfg.last_name);
                let generation = self.next_generation;
                let session = Session::new(net, &info, &name, cfg.scan_distance, cfg.fetch_offline_im, generation, now);
                self.session = Some(session);
                self.logging_in = true;
                self.logged_in_as(info.agent_id);
                self.balance_asked = false;
                self.commands.groups_session_began();
                self.commands.dialogs_session_began();
                self.commands.requests_session_began();
            }
            Outcome::NeedsOperator(failure) => {
                info!("login needs the operator ({}): {}", failure.reason, failure.message);
                self.reconciler.login_needs_operator(&failure);
            }
            Outcome::Refused(failure) => {
                info!("login refused ({}): {}", failure.reason, failure.message);
                if let Some(delay) = self.reconciler.login_refused(&failure, now) {
                    info!("next login in {}, asking for the last location", seconds(delay));
                }
            }
            Outcome::Temporary(failure) => {
                info!("login failed ({}): {}", failure.reason, failure.message);
                let delay = self.reconciler.login_failed(now);
                info!("next login in {}", seconds(delay));
            }
        }
    }

    /// A login was accepted for this avatar. The bot knows its own
    /// avatar from now on, with a session and without one.
    fn logged_in_as(&mut self, agent: Uuid) {
        self.inventory.agent = agent;
        self.me = Some(agent);
    }

    pub fn drop_session(&mut self) {
        if let Some(session) = self.session.take() {
            self.next_generation = session.generation() + 1;
        }
        self.names_url = None;
        self.lookups.search_url = None;
        self.lookups.profile_url = None;
        self.lookups.chat_sessions_url = None;
        self.lookups.experience_url = None;
        self.inventory.urls = None;
        self.inventory.generation = None;
        self.commands.session_lost();
        // A lookup a handler waits for gets no answer any more, and what
        // the grid told of owners and names was of this session.
        self.wanted.fail_all("the session was lost", Instant::now());
        self.wanted.forget_lists();
        self.objects_gone("the session was lost", Instant::now());
        self.name_searches.clear();
        self.group_searches.clear();
        self.told = events::Told::default();
        // Those left behind fire no `avatar:left`, and the first list
        // after the next login fires nothing.
        self.around = None;
        // What the bot knew of the avatar ends with the session, without
        // an event: the next arrival is a login.
        self.logging_in = true;
        self.seated = false;
        self.worn.clear();
        self.outfit_event = None;
        self.rlv.forget_waiting();
        // The objects of the next session are other objects.
        self.rlv.session_ended();
    }

    /// Reads the Current Outfit folder and compares it with what is
    /// attached when it is time for each (see `Commands::entered_region`),
    /// and fires `attachments_restored` once the outfit is complete.
    fn restore_attachments(&mut self, now: Instant) {
        on_simulator!(self, |commands, grid| commands.restore_due(grid, now));
        self.fire_outfit(now);
    }

    /// Whether the outfit has come to be complete, after something that
    /// can complete it, and the event if it has.
    fn check_outfit(&mut self, now: Instant) {
        on_simulator!(self, |commands, grid| commands.outfit_check(grid, now));
        self.fire_outfit(now);
    }

    /// Fires `attachments_restored` when the commands found the outfit
    /// complete, and keeps it for the handlers enabled after it.
    fn fire_outfit(&mut self, now: Instant) {
        let Some(complete) = self.commands.take_outfit_complete() else {
            return;
        };
        let restored = events::AttachmentsRestored {
            time: wall_clock(),
            missing: complete.missing,
            compared: complete.compared,
        };
        self.outfit_event = Some(restored.clone());
        self.fire_own(events::Event::AttachmentsRestored(restored), now);
    }

    /// Decides the requests that waited too long for the grid to say who
    /// is behind them (see `Commands::requests_due`).
    fn decide_requests(&mut self, now: Instant) {
        on_simulator!(self, |commands, grid| commands.requests_due(grid, now));
        self.take_moves(now);
        self.take_arrivals(now);
    }

    /// Hands the handlers every request that began to wait since this
    /// was last called, in their order: its event fires, the handlers
    /// act on it, and the line that says it waits is written if it still
    /// does. A request that no longer waits when its turn comes, as a
    /// newer one of the same avatar or script took its place or the
    /// session ended, fires nothing. This is called wherever a request
    /// can have begun to wait, and before the modules are told what
    /// changed: they hear of a request only when the handlers have had
    /// it.
    fn take_arrivals(&mut self, now: Instant) {
        for arrival in self.commands.take_arrivals() {
            if !self.commands.request_waits(arrival.number) {
                continue;
            }
            self.fire(&arrival.event, now);
            self.service_handlers(now);
            self.commands.tell_arrival(&arrival);
        }
        // What a handler's `accept` left waiting after all: the handler
        // says why, and then the log says that the request waits.
        for number in self.commands.take_put_back() {
            self.service_handlers(now);
            self.commands.tell_waits(number);
        }
    }

    /// Looks at the `scan` commands that wait for the simulator (see
    /// `Commands::scans_due`).
    pub fn scan_objects(&mut self, now: Instant) {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = self.grid.as_mut() {
            return self.commands.scans_due(Some(grid), now);
        }
        let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
        self.commands.scans_due(live.as_mut(), now);
    }

    /// Notices a hand-over to another simulator: the inventory services
    /// the bot knows are the old one's, and so is whatever a command is
    /// asking them.
    fn follow_simulator(&mut self) {
        let generation = self.session.as_ref().map(Session::generation);
        if generation != self.inventory.generation {
            if self.inventory.generation.is_some() && generation.is_some() {
                self.inventory.urls = None;
                self.commands.simulator_changed();
            }
            self.inventory.generation = generation;
        }
    }

    /// The grid answered an avatar search: the lookups of a name and the
    /// commands waiting for it go on.
    pub fn avatars_found(&mut self, query: Uuid, avatars: &[(Uuid, String)], now: Instant) {
        self.names_searched(query, Some(avatars), "", now);
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = self.grid.as_mut() {
            for sent in self.commands.avatars_found(query, avatars, Some(grid), now) {
                self.record_sent(sent, now);
            }
            self.take_moves(now);
            self.service_handlers(now);
            self.take_arrivals(now);
            return;
        }
        let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
        for sent in self.commands.avatars_found(query, avatars, live.as_mut(), now) {
            self.record_sent(sent, now);
        }
        self.take_moves(now);
        self.service_handlers(now);
        self.take_arrivals(now);
    }

    /// One message of the grid answered a search for groups: the lookup
    /// of a name that waits for it is answered with the one group of that
    /// name, its name kept with those the grid told; it fails where more
    /// than one has it, and where the first answer lists no group at all.
    /// Otherwise the search goes on until `GROUP_SEARCH_SETTLE` passes
    /// without an answer. An answer to no search under way is dropped.
    pub fn groups_found(&mut self, query: Uuid, groups: &[FoundGroup], now: Instant) {
        let Some(at) = self.group_searches.iter().position(|search| search.query == query) else {
            return;
        };
        let search = &mut self.group_searches[at];
        let name = search.name;
        let named: Vec<&FoundGroup> = groups.iter().filter(|group| name.is(&group.name)).collect();
        let outcome = match named[..] {
            [group] => {
                self.told.groups.insert(group.id, group.name.clone());
                Ok(events::Found::Group(events::Group::new(group.id, &group.name)))
            }
            [] if groups.is_empty() && search.last.is_none() => Err(no_group_named(&name)),
            [] => {
                search.last = Some(now);
                return;
            }
            _ => Err(groups_named(named.len(), &name)),
        };
        self.group_searches.remove(at);
        self.answer_lookups(vec![(events::Lookup::GroupNamed(name), outcome)], now);
    }

    /// The searches for groups whose last answer came `GROUP_SEARCH_SETTLE`
    /// ago have found no group of their name, and those whose lookup no
    /// longer waits are forgotten. True when a lookup failed.
    fn settle_group_searches(&mut self, now: Instant) -> bool {
        let wanted = &self.wanted;
        self.group_searches
            .retain(|search| wanted.waits(&events::Lookup::GroupNamed(search.name)));
        let (settled, going): (Vec<GroupSearch>, Vec<GroupSearch>) = std::mem::take(&mut self.group_searches)
            .into_iter()
            .partition(|search| search.last.is_some_and(|last| now >= last + GROUP_SEARCH_SETTLE));
        self.group_searches = going;
        let mut waited = false;
        for search in settled {
            let lookup = events::Lookup::GroupNamed(search.name);
            waited |= self.wanted.answer(lookup, Err(no_group_named(&search.name)), now);
        }
        waited
    }

    /// The grid could not search for avatars: the lookups of a name and
    /// the commands waiting for the search fail.
    pub fn avatar_search_failed(&mut self, query: Uuid, reason: &str, now: Instant) {
        let waited = self.names_searched(query, None, reason, now);
        self.commands.lookup_failed(query, reason);
        if waited {
            self.service_handlers(now);
        }
    }

    /// Answers the lookups of a name that waited for the search `query`:
    /// each by the avatar among `avatars` whose full name is the name,
    /// whatever the case of its letters, which a command for that name
    /// then finds without a search, or as failed where there is none, or
    /// with `reason` where the search gave nothing. True when a handler
    /// waited for one.
    fn names_searched(&mut self, query: Uuid, avatars: Option<&[(Uuid, String)]>, reason: &str, now: Instant) -> bool {
        let searched: Vec<events::AvatarName> = self
            .name_searches
            .iter()
            .filter(|(asked, _)| *asked == query)
            .map(|(_, name)| *name)
            .collect();
        self.name_searches.retain(|(asked, _)| *asked != query);
        let mut waited = false;
        for name in searched {
            let outcome = match avatars.map(|avatars| commands::exact_match(name.as_str(), avatars)) {
                Some(Some((id, proper))) => {
                    self.commands.remember(name.as_str(), *id, proper);
                    let known = self.names_known(*id, now);
                    Ok(events::Found::Avatar(events::Avatar::new(*id, proper, known.as_ref())))
                }
                Some(None) => Err(nobody_named(&name)),
                None => Err(reason.to_string()),
            };
            waited |= self.wanted.answer(events::Lookup::Avatar(name), outcome, now);
        }
        waited
    }

    /// Fires a `moved` event for every movement the commands have begun
    /// since this was last asked, and a `sent:chat` event for every line
    /// of chat they have said. Whoever calls this lets the handlers go
    /// on afterwards.
    fn take_moves(&mut self, now: Instant) {
        self.fire_moves(None, now);
    }

    /// The same, naming `handler` for those of a handler's command.
    fn fire_moves(&mut self, handler: Option<&str>, now: Instant) {
        for began in self.commands.take_moves() {
            let by = began.origin.sent_by();
            let sender = match began.origin {
                commands::Origin::Rlv(who) => Some(who),
                _ => None,
            };
            let event = events::Event::Moved(events::Moved {
                time: wall_clock(),
                kind: began.kind,
                by,
                handler: handler.filter(|_| by == events::SentBy::Handler).map(str::to_string),
                sender,
                to: began.to,
                object: began.object,
            });
            self.fire(&event, now);
        }
        // What a `say`, `shout` or `whisper` command handed to the
        // simulator is an event as well, whoever gave the command.
        for said in self.commands.take_said() {
            let event = events::sent_chat(&said, wall_clock());
            self.fire(&event, now);
        }
    }

    /// The answer to the `status` command as `via` gets it: with the
    /// money lines for an interface that may pay.
    pub fn status(&self, via: Interface) -> String {
        let avatar = format!("{} {}", self.config.first_name, self.config.last_name);
        let money = self.config.payments.as_ref().filter(|payments| payments.may(via)).map(|_| {
            let blocked = commands::descriptions_blocked(self.rlv.in_force());
            (self.commands.balance(), self.commands.limit_text(), blocked)
        });
        status_answer(&avatar, &self.place_status(), money)
    }

    /// The lines of `status` about where the avatar is and what is held.
    fn place_status(&self) -> String {
        let here = self.session.as_ref().and_then(|session| {
            let region = session.region()?;
            Some(Whereabouts {
                region,
                position: session.position(),
                seat: session.seat(),
                seat_name: session.seat_name(),
            })
        });
        status_text(here, &self.placement, self.manual)
    }

    /// Carries out a command from the control socket or the startup
    /// script.
    pub fn control(&mut self, request: Request, reply: Sender<Response>, now: Instant) -> Flow {
        self.control_as(request, reply, false, Interface::Ctl, now)
    }

    /// Carries out a command. `own` for one the page of the web interface
    /// sent by itself: it is never the exempt command of an RLV override,
    /// which it leaves in place, and the operator log gets no line for it.
    /// `via` is the interface it came through, which decides whether it
    /// may pay and what `status` shows.
    fn control_as(&mut self, request: Request, reply: Sender<Response>, own: bool, via: Interface, now: Instant) -> Flow {
        let flow = match request {
            // The command itself is what everything looks at.
            Request::Spawn(request) => {
                let (spawned, answer) = mpsc::channel();
                let flow = self.carry_out(*request, spawned, own, via, now);
                Bot::spawned(answer, &reply);
                flow
            }
            request => self.carry_out(request, reply, own, via, now),
        };
        // So is a dialog the command answered or ignored.
        self.fire_dialogs(now);
        // An instant message that went out is an event for the handlers.
        self.service_handlers(now);
        flow
    }

    /// The answer of a spawned command: its own if it has one by now,
    /// `spawned` if it goes on by itself. One that will get none gets
    /// none here either.
    fn spawned(answer: Receiver<Response>, reply: &Sender<Response>) {
        let _ = match answer.try_recv() {
            Ok(response) => reply.send(response),
            Err(mpsc::TryRecvError::Empty) => reply.send(Response::Ok(Some("spawned".to_string()))),
            Err(mpsc::TryRecvError::Disconnected) => Ok(()),
        };
    }

    fn carry_out(&mut self, request: Request, reply: Sender<Response>, own: bool, via: Interface, now: Instant) -> Flow {
        // While RLV is in override, the next command but these is
        // exempt from the restrictions, and RLV is on again with it. No
        // restriction applies to `friends` and `profile`, so they have no
        // use for one; `scan` is held to some, and uses it up.
        let never = matches!(
            request,
            Request::Rlv(_)
                | Request::Status
                | Request::Perms(_)
                | Request::Autoreply(_)
                | Request::Handler(_)
                | Request::Global(_)
                | Request::Sub(_)
                | Request::Xmpp(_)
                | Request::Friends
                | Request::Profile(_)
                | Request::Shutdown
                | Request::Sleep(_)
                | Request::Pay { .. }
                | Request::Prices(_)
                | Request::Payees
                | Request::Group(GroupRequest::List | GroupRequest::Info(_) | GroupRequest::Invitations)
                | Request::Dialog(DialogRequest::List { .. })
                | Request::Ding { .. }
        );
        let exempt = !never && !own && self.rlv.take_override(request.name());
        match request {
            Request::Ding { file, sinks } => {
                let origin = if own { commands::Origin::Page } else { commands::Origin::Operator };
                self.ding(origin, None, file, sinks, reply);
            }
            Request::Status => {
                // The client may have gone away; nothing depends on it.
                let _ = reply.send(Response::Ok(Some(self.status(via))));
            }
            request @ (Request::Pay { .. } | Request::Prices(_) | Request::Payees) => {
                self.money_command(request, reply, own, via, now);
            }
            request @ (Request::Persist { .. } | Request::Home) => self.placement_command(&request, own, exempt, &reply, now),
            Request::Rlv(RlvRequest::Mode(mode)) => {
                let _ = reply.send(match self.rlv.set_mode(mode) {
                    Ok(line) => Response::Ok(Some(line)),
                    Err(reason) => {
                        info!("control: rlv mode refused: {reason}");
                        Response::Error(reason)
                    }
                });
            }
            Request::Rlv(RlvRequest::PersistOverride { sit, tp }) => {
                let line = self.rlv.set_overridden(PersistOverride { sit, tp });
                let _ = reply.send(Response::Ok(Some(line)));
            }
            Request::Rlv(RlvRequest::Reset) => {
                let line = self.rlv.reset();
                let _ = reply.send(Response::Ok(Some(line)));
            }
            Request::Rlv(RlvRequest::Persist(follow)) => {
                let setting = if follow { RlvPersist::Follow } else { RlvPersist::Drop };
                let line = self.rlv.set_persist(setting);
                let _ = reply.send(Response::Ok(Some(line)));
            }
            Request::Rlv(RlvRequest::Status) => {
                let _ = reply.send(Response::Ok(Some(self.rlv.status())));
            }
            Request::Rlv(RlvRequest::Cmd(text)) => self.rlv_command(&text, &reply, now),
            request @ Request::Autoreply(_) => {
                let changes = !matches!(request, Request::Autoreply(AutoreplyRequest::Status));
                let _ = reply.send(match self.handler_command(&request, own, false, now) {
                    Ok(answer) => {
                        if changes {
                            info!("control: {answer}");
                        }
                        Response::Ok(Some(answer))
                    }
                    Err(reason) => {
                        info!("control: autoreply refused: {reason}");
                        Response::Error(reason)
                    }
                });
            }
            // The auto-accept rules are a handler's: it answers, and the
            // log says what the operator changed.
            request @ Request::Perms(PermsRequest::Autoaccept { .. } | PermsRequest::Revoke { .. }) => {
                let _ = reply.send(match self.handler_command(&request, own, false, now) {
                    Ok(answer) => {
                        for line in answer.lines() {
                            self.commands.tell(format!("control: perms: {line}"));
                        }
                        Response::Ok(Some(answer))
                    }
                    Err(reason) => {
                        if !own {
                            commands::log_refusal("control", "perms", &reason);
                        }
                        Response::Error(reason)
                    }
                });
            }
            // The rules as the handler prints them, and after them the
            // requests that wait, which the bot keeps.
            request @ Request::Perms(PermsRequest::Status) => {
                let _ = reply.send(match self.handler_command(&request, own, false, now) {
                    Ok(rules) => {
                        let mut lines = vec![rules];
                        lines.extend(self.commands.requests_status());
                        Response::Ok(Some(lines.join("\n")))
                    }
                    Err(reason) => {
                        if !own {
                            commands::log_refusal("control", "perms", &reason);
                        }
                        Response::Error(reason)
                    }
                });
            }
            request @ Request::Handler(_) => {
                let changes = matches!(&request, Request::Handler(request) if request.changes());
                let _ = reply.send(match self.handler_command(&request, own, false, now) {
                    Ok(answer) => {
                        if changes && !own {
                            info!("control: {}", answer.replace('\n', "; "));
                        }
                        Response::Ok(Some(answer))
                    }
                    Err(reason) => {
                        if !own {
                            info!("control: handler refused: {reason}");
                        }
                        Response::Error(reason)
                    }
                });
            }
            // The global variables are the handlers' too.
            request @ Request::Global(_) => {
                let changes = matches!(&request, Request::Global(request) if request.changes());
                let _ = reply.send(match self.handler_command(&request, own, false, now) {
                    Ok(answer) => {
                        // What changed a variable is in the log, whoever
                        // gave the command.
                        if changes {
                            self.commands.tell(format!("control: {}", answer.replace('\n', "; ")));
                        }
                        Response::Ok(Some(answer))
                    }
                    Err(reason) => {
                        if !own {
                            commands::log_refusal("control", "global", &reason);
                        }
                        Response::Error(reason)
                    }
                });
            }
            // The subs are the handlers' too, and changing one is in the
            // log as changing a handler is.
            request @ Request::Sub(_) => {
                let changes = matches!(&request, Request::Sub(request) if request.changes());
                let _ = reply.send(match self.handler_command(&request, own, false, now) {
                    Ok(answer) => {
                        if changes && !own {
                            info!("control: {}", answer.replace('\n', "; "));
                        }
                        Response::Ok(Some(answer))
                    }
                    Err(reason) => {
                        if !own {
                            info!("control: sub refused: {reason}");
                        }
                        Response::Error(reason)
                    }
                });
            }
            // A call of a sub and an if block are carried out by the
            // handlers over time, as the operator's commands, and answered
            // when they end.
            // A local of the startup script is the handlers', which refuse
            // it from anywhere else.
            request @ Request::Local { .. } => {
                let _ = reply.send(match self.handler_command(&request, own, false, now) {
                    Ok(answer) => Response::Ok(Some(answer)),
                    Err(reason) => Response::Error(reason),
                });
            }
            request @ (Request::Call { .. } | Request::If(_) | Request::For(_)) => {
                self.look_at_state(now);
                let standing = Standing::Operator { exempt, page: own, via };
                let unanswered = self.with_handlers(|handlers, bot| handlers.command_later(&request, standing, reply, bot, now));
                if let Some(reply) = unanswered {
                    let _ = reply.send(Response::Error(match &request {
                        Request::Call { name, .. } => crate::control::unknown_command(name),
                        _ => no_handler_answers(&request),
                    }));
                }
            }
            Request::Xmpp(request) => {
                let _ = reply.send(match self.xmpp_command(request) {
                    Ok(answer) => Response::Ok(Some(answer)),
                    Err(reason) => Response::Error(reason),
                });
            }
            Request::Shutdown => {
                info!("control: shutdown");
                let _ = reply.send(Response::Ok(None));
                return self.stop();
            }
            request => {
                let origin = if own {
                    commands::Origin::Page
                } else if exempt {
                    commands::Origin::Exempt
                } else {
                    commands::Origin::Operator
                };
                // A join or an acceptance may pay a fee: a row the limit
                // needs is written first, if it can be now.
                let pays = matches!(
                    &request,
                    Request::Group(GroupRequest::Join { pay: Some(_), .. }) | Request::Accept { pay: Some(_), .. }
                );
                if pays {
                    let unwritten = self.logs.retry_transactions();
                    self.commands.set_unwritten(unwritten);
                }
                #[cfg(any(test, feature = "testing"))]
                if self.grid.is_some() {
                    let sent = self.with_grid(|commands, grid| commands.handle_through(origin, via, request, reply, Some(grid), now));
                    if let Some(sent) = sent.flatten() {
                        self.record_sent(sent, now);
                    }
                    self.take_moves(now);
                    self.take_transactions(now);
                    return Flow::Continue;
                }
                let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
                if let Some(sent) = self.commands.handle_through(origin, via, request, reply, live.as_mut(), now) {
                    self.record_sent(sent, now);
                }
                self.take_moves(now);
                self.take_transactions(now);
            }
        }
        Flow::Continue
    }

    /// `pay`, `prices` and `payees`, for an interface that may pay. They
    /// never move the avatar and no RLV restriction applies to them.
    fn money_command(&mut self, request: Request, reply: Sender<Response>, own: bool, via: Interface, now: Instant) {
        let origin = if own { commands::Origin::Page } else { commands::Origin::Operator };
        self.money_command_as(origin, request, reply, via, now);
    }

    /// `money_command` for a command of `origin`. A quiet origin, a
    /// handler's or the page's own, gets no line in the operator log for
    /// a refusal: a handler writes its own.
    fn money_command_as(&mut self, origin: commands::Origin, request: Request, reply: Sender<Response>, via: Interface, now: Instant) {
        let command = request.name();
        let refusal = match &self.config.payments {
            None => Some("payments are not enabled: the config has no `[payments]` table".to_string()),
            Some(payments) if !payments.may(via) => Some(format!(
                "payments are not enabled for `{via}`: `perms` in the config's `[payments]` table does not list it"
            )),
            Some(_) => None,
        };
        if let Some(reason) = refusal {
            let what = match &request {
                Request::Pay { amount, payee, .. } => format!("pay L${amount} to {}", payee_words(payee)),
                _ => command.to_string(),
            };
            if !origin.quiet() {
                info!("{via}: {what} refused: {reason}");
            }
            let _ = reply.send(Response::Error(reason));
            return;
        }
        if matches!(request, Request::Pay { .. }) {
            // A row the limit needs is written first, if it can be now.
            let unwritten = self.logs.retry_transactions();
            self.commands.set_unwritten(unwritten);
        }
        #[cfg(any(test, feature = "testing"))]
        if self.grid.is_some() {
            self.with_grid(|commands, grid| commands.money_command(origin, via, request, reply, Some(grid), now));
            return;
        }
        let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
        self.commands.money_command(origin, via, request, reply, live.as_mut(), now);
    }

    /// Asks the grid for the avatar's balance, once after each login, when
    /// payments are switched on.
    fn ask_balance(&mut self, now: Instant) {
        if self.config.payments.is_none() || self.balance_asked {
            return;
        }
        if let Some(session) = &mut self.session {
            if session.request_balance(now).is_ok() {
                self.balance_asked = true;
            }
        }
    }

    /// Gives up on the payment commands that waited too long.
    fn pay_due(&mut self, now: Instant) {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = self.grid.as_mut() {
            return self.commands.money_due(Some(grid), now);
        }
        let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
        self.commands.money_due(live.as_mut(), now);
    }

    // -------------------------------------------------------------- RLV

    /// `rlv cmd`: RLV commands of the operator's, dealt with at once as
    /// if an object had sent them, with the avatar itself as the sender.
    fn rlv_command(&mut self, text: &str, reply: &Sender<Response>, now: Instant) {
        let refuse = |reason: String| {
            info!("control: rlv cmd refused: {reason}");
            let _ = reply.send(Response::Error(reason));
        };
        if !self.rlv.is_on() {
            return refuse("RLV is off; `rslbot ctl rlv mode on` switches it on".to_string());
        }
        let issuer = Issuer::operator(self.inventory.agent);
        let outcomes = self.rlv_message(&issuer, text, now);
        if outcomes.is_empty() {
            return refuse(format!("there is no RLV command in \"{text}\""));
        }
        let carried_out = outcomes.iter().all(|(_, outcome)| outcome.is_ok());
        let lines: Vec<String> = outcomes
            .into_iter()
            .map(|(command, outcome)| match outcome {
                Ok(Some(said)) => format!("{command}: {said}"),
                Ok(None) => format!("{command}: ok"),
                Err(reason) => format!("{command}: {reason}"),
            })
            .collect();
        let answer = lines.join("\n");
        // The client may have gone away; the commands are dealt with.
        let _ = reply.send(match carried_out {
            true => Response::Ok(Some(answer)),
            false => Response::Error(answer),
        });
    }

    /// An object said RLV commands to its owner: now if the avatar can
    /// act, and otherwise once it can, after what waits already.
    fn rlv_heard(&mut self, issuer: Issuer, text: String, now: Instant) {
        if self.can_act() && !self.rlv.has_waiting() {
            self.rlv_message(&issuer, &text, now);
        } else {
            self.rlv.keep(issuer, text);
        }
    }

    /// Whether the avatar is in a region and not on its way out of it.
    fn can_act(&self) -> bool {
        self.session.as_ref().is_some_and(|session| session.present().is_ok())
    }

    /// Deals with the RLV messages that waited for the avatar, for as
    /// long as it can act: one of them may send it off again.
    fn rlv_waiting(&mut self, now: Instant) {
        while self.can_act() {
            let Some((issuer, text)) = self.rlv.next_waiting() else {
                return;
            };
            self.rlv_message(&issuer, &text, now);
        }
    }

    /// Deals with the RLV commands of one message, in order. Returns each
    /// with what became of it: what was said for a query, nothing more
    /// for a command that was carried out or begun, or why it was not.
    fn rlv_message(&mut self, issuer: &Issuer, text: &str, now: Instant) -> Vec<(String, Result<Option<String>, String>)> {
        let mut outcomes = Vec::new();
        for piece in rlv::parse(text) {
            let command = match piece {
                Ok(command) => command,
                Err(malformed) => {
                    info!("rlv: {issuer}: {}: malformed: {}", malformed.text, malformed.reason);
                    outcomes.push((malformed.text, Err(format!("malformed: {}", malformed.reason))));
                    continue;
                }
            };
            // A restriction and a clear are the store's alone.
            if let Some(step) = self.rlv.restrict(issuer, &command) {
                outcomes.push((
                    command.text,
                    match step {
                        Step::Failed(reason) => Err(reason),
                        _ => Ok(None),
                    },
                ));
                continue;
            }
            let outcome = self.rlv_force(issuer, &command, now);
            outcomes.push((command.text, outcome));
        }
        outcomes
    }

    /// Deals with one RLV command that is neither a restriction nor a
    /// clear, and with what becomes of it. A forced movement that was
    /// begun is an event for the handlers, as any command's is.
    fn rlv_force(&mut self, issuer: &Issuer, command: &Command, now: Instant) -> Result<Option<String>, String> {
        #[cfg(any(test, feature = "testing"))]
        let on_stand_in = self.with_grid(|commands, grid| rlv::deal(command, issuer, commands, Some(grid), now));
        #[cfg(not(any(test, feature = "testing")))]
        let on_stand_in = None;
        let step = on_stand_in.unwrap_or_else(|| {
            let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
            rlv::deal(command, issuer, &mut self.commands, live.as_mut(), now)
        });
        self.take_moves(now);
        self.service_handlers(now);
        match step {
            Step::Said(said) => Ok(Some(said)),
            Step::Done | Step::Moved(_) => Ok(None),
            Step::Failed(reason) => Err(reason),
        }
    }

    /// `object` has been described, or the time to look for it is over:
    /// the commands that waited for it are dealt with again, by the
    /// restrictions in force now.
    fn looked_for(&mut self, object: Uuid, described: bool, now: Instant) {
        #[cfg(any(test, feature = "testing"))]
        let on_stand_in = self.with_grid(|commands, grid| match described {
            true => commands.described(object, Some(grid), now),
            false => commands.not_described(object, Some(grid), now),
        });
        #[cfg(not(any(test, feature = "testing")))]
        let on_stand_in: Option<()> = None;
        if on_stand_in.is_none() {
            let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
            match described {
                true => self.commands.described(object, live.as_mut(), now),
                false => self.commands.not_described(object, live.as_mut(), now),
            }
        }
        // A sit carried out now moves the avatar as a command does.
        self.take_moves(now);
        self.service_handlers(now);
    }

    /// A `persist` or `home` command, which the handler that holds the
    /// placement answers. One of the operator's that was carried out
    /// gives up a startup script that still waits, and ends the wait of
    /// earlier `requesttp` commands.
    fn placement_command(&mut self, request: &Request, own: bool, exempt: bool, reply: &Sender<Response>, now: Instant) {
        let what = match request {
            Request::Persist { location, sit } => {
                let (location, sit) = (location.as_deref().unwrap_or("cur"), sit.as_deref().unwrap_or("cur"));
                format!("persist {location} {sit}")
            }
            _ => "home".to_string(),
        };
        let outcome = self.handler_command(request, own, exempt, now);
        // The client may have gone away; nothing depends on it.
        let _ = reply.send(match outcome {
            Ok(placement) => {
                info!("control: {what}");
                self.give_up_script("a placement was persisted before the avatar was in place");
                // An answer to an earlier `requesttp` must not take the
                // avatar away.
                self.commands.forget_requests();
                Response::Ok(Some(placement))
            }
            Err(reason) => {
                info!("control: {what} refused: {reason}");
                Response::Error(reason)
            }
        });
    }

    /// A control command that is a handler's to answer: the handlers
    /// are offered it in their order, and told whether the operator gave
    /// it, as the one command an override exempts or not, or a module by
    /// itself. One that none of them takes is refused.
    fn handler_command(&mut self, request: &Request, own: bool, exempt: bool, now: Instant) -> Result<String, String> {
        let origin = match (own, exempt) {
            (true, _) => commands::Origin::Page,
            (false, true) => commands::Origin::Exempt,
            (false, false) => commands::Origin::Operator,
        };
        // What the handler reads of the avatar is what it was last told.
        self.look_at_state(now);
        let answer = self.with_handlers(|handlers, bot| handlers.command(request, origin, bot, now));
        answer.unwrap_or_else(|| Err(no_handler_answers(request)))
    }

    /// A line of local chat arrived. It is recorded as it was said; what
    /// an object says to its owner may be RLV commands, which RLV has
    /// first; and then it is an event for the handlers, unless the avatar
    /// said it itself or RLV keeps it from the avatar.
    fn chat_heard(&mut self, message: session::Message, now: Instant) {
        let rlv = rlv::sender(&message).filter(|_| self.rlv.is_on());
        let text = message.text.clone();
        // The event does not wait for a name the grid has yet to give.
        let known = |id| self.recorder.known(id, now).or_else(|| self.commands.names_of(id));
        let event = events::chat(&message, &known, wall_clock());
        self.record(Channel::Chat, message, now);
        if let Some(issuer) = rlv {
            self.rlv_heard(issuer, text, now);
        }
        let heard = match &event {
            Some(events::Event::Chat(chat)) => self.hears(chat),
            _ => false,
        };
        if let Some(event) = event.filter(|_| heard) {
            self.fire(&event, now);
            self.service_handlers(now);
        }
    }

    /// Whether a line of local chat is one the handlers hear. Not one
    /// the bot's own avatar said, which the simulator sends back:
    /// `sent:chat` has fired for it. And not one RLV hides from the
    /// avatar, which is asked for every kind but what a script says to
    /// its owner and to the avatar alone.
    fn hears(&self, chat: &events::Chat) -> bool {
        let (speaker, owner) = match &chat.sender {
            events::Sender::Avatar(avatar) if Some(avatar.uuid) == self.own_id() => return false,
            events::Sender::Avatar(avatar) => (avatar.uuid, None),
            events::Sender::Object(object) => {
                let owner = object.owner.as_ref().map(|owner| match owner {
                    events::Owner::Avatar(avatar) => avatar.uuid,
                    events::Owner::Group(group) => group.uuid,
                });
                // An object the simulator did not name is no exception
                // of any restriction.
                (object.uuid.unwrap_or_default(), owner)
            }
            events::Sender::System(_) => return true,
        };
        if matches!(chat.kind, events::ChatKind::Owner | events::ChatKind::Direct) {
            return true;
        }
        let limits = Limits::new(self.rlv.in_force(), None);
        limits.hears(speaker, owner, rlv::is_emote(&chat.text)).is_ok()
    }

    /// The bot's own avatar: the one the last successful login was for.
    fn own_id(&self) -> Option<Uuid> {
        // The stand-in is a simulator the bot has logged in to, as its
        // own agent.
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = self.grid.as_ref() {
            return Some(grid.own);
        }
        self.me
    }

    /// An instant message arrived: RLV may hide it, and otherwise it is
    /// an event for the handlers, which may answer it.
    fn im_received(&mut self, mut message: session::Message, now: Instant) {
        if let session::Source::Avatar { id: from, name } = &message.source {
            let (from, name) = (*from, name.clone());
            self.commands.im_received(from);
            let limits = Limits::new(self.rlv.in_force(), None);
            if let Err(refusal) = limits.recvim(from) {
                // A message stored while the avatar was offline gets no
                // answer.
                let live = message.sent_at.is_none();
                message.text = format!("(blocked by RLV: {})", refusal.rule);
                self.record(Channel::Im, message, now);
                if live {
                    self.answer(from, name, RLV_RECVIM_REPLY.to_string(), now);
                }
                return;
            }
        }
        // The event does not wait for a name the grid has yet to give.
        let known = |id| self.recorder.known(id, now).or_else(|| self.commands.names_of(id));
        let event = events::im(&message, &known, wall_clock());
        self.record(Channel::Im, message, now);
        self.fire(&event, now);
        self.service_handlers(now);
    }

    /// Sends `to` the reply RLV viewers give to a blocked message and
    /// records it; returns whether it went out. It is no `im` command:
    /// no event fires for it and it starts no pause.
    fn answer(&mut self, to: Uuid, name: String, text: String, now: Instant) -> bool {
        if let Err(why) = self.send_autoresponse(to, &text, now) {
            info!(
                "rlv: the reply to a blocked message was not sent to {}: {why}",
                commands::whom(to, &name)
            );
            return false;
        }
        let message = session::Message {
            kind: "im_auto".to_string(),
            source: session::Source::Avatar { id: to, name },
            sent_at: None,
            text,
        };
        self.record(Channel::Im, message, now);
        true
    }

    fn send_autoresponse(&mut self, to: Uuid, text: &str, now: Instant) -> Result<(), String> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = self.grid.as_mut() {
            return grid.autoresponse(to, text, now);
        }
        match self.session.as_mut() {
            Some(session) => session.autoresponse(to, text, now),
            None => Err(session::NOT_CONNECTED.to_string()),
        }
    }

    /// Puts an instant message an `im` command sent into the message log,
    /// as an automatic response or a plain message, and fires its event.
    /// Whoever calls this lets the handlers go on afterwards.
    fn record_sent(&mut self, sent: SentIm, now: Instant) {
        let known = |id| self.recorder.known(id, now).or_else(|| self.commands.names_of(id));
        let event = events::sent_im(&sent, &known, wall_clock());
        let kind = if sent.auto { "im_auto" } else { "im_out" };
        let source = session::Source::Avatar {
            id: sent.to,
            name: sent.name,
        };
        let message = session::Message {
            kind: kind.to_string(),
            source,
            sent_at: None,
            text: sent.text,
        };
        self.record(Channel::Im, message, now);
        self.fire(&event, now);
    }

    /// Calls `call` with the handlers and the bot as a handler sees it.
    /// The handlers are out of the bot meanwhile, and what they are
    /// shown of the avatar is as it is now.
    fn with_handlers<T>(&mut self, call: impl FnOnce(&mut Set, &Bot) -> T) -> T {
        self.sight = self.present_state();
        let mut handlers = std::mem::take(&mut self.handlers);
        let result = call(&mut handlers, self);
        self.handlers = handlers;
        result
    }

    /// Hands an event to every handler that wants it, in their order,
    /// after the bot has looked at it itself. Whoever calls this lets the
    /// handlers go on afterwards.
    fn fire(&mut self, event: &events::Event, now: Instant) {
        self.take_note(event);
        // It is ready with what the grid told the bot before.
        let mut event = event.clone();
        self.told.fill(&mut event, &self.commands.group_names());
        self.with_handlers(|handlers, bot| handlers.fire(&event, bot, now));
    }

    /// What the bot itself does about an event: it keeps what a
    /// `placement` event says is held, lets the rest of the startup
    /// script run on the first `placed`, and gives that script up when a
    /// command that is not a handler's moves the avatar first.
    fn take_note(&mut self, event: &events::Event) {
        match event {
            events::Event::Placement(change) => {
                let was_manual = self.manual;
                self.manual = change.mode == events::PlacementMode::Manual;
                self.placement = Placement {
                    location: change.location.clone(),
                    sit: change.sit,
                };
                if !self.manual {
                    info!("placement: holding {}", self.placement);
                    // An answer to an earlier `requesttp` must not take
                    // the avatar away from what is held.
                    self.commands.forget_requests();
                } else if !was_manual {
                    info!("placement: manual; the avatar stays where commands put it until `persist` or `home`");
                }
            }
            events::Event::Placed { .. } => {
                if self.script.release() {
                    operator_line("startup: the avatar is in place; carrying out the rest of the startup script");
                }
            }
            events::Event::Moved(moved) if moved.by != events::SentBy::Handler => {
                self.give_up_script("the avatar was moved before it was in place");
            }
            // Nobody's doing, and never fired by the bot: the scripted
            // handlers make one for the handler whose pace has passed.
            events::Event::Timer { .. } => {}
            _ => {}
        }
    }

    /// Goes on with the handlers: lets them take the answers their
    /// commands got, and does what every one that can go on asks for
    /// next, a command, an event or a look for an object, until none has
    /// more to ask for. Returns whether anything was done.
    fn service_handlers(&mut self, now: Instant) -> bool {
        // A lookup that ran out of time has failed, for whoever waits, a
        // search for groups that has gone quiet has found nothing, and one
        // of the avatars nearby may be answered by now.
        // A list of the objects nearby is answered at its time limit with
        // what the bot knows, before the limit fails it.
        self.settle_objects(now);
        self.wanted.due(now);
        self.settle_group_searches(now);
        self.settle_nearby(now);
        let mut acted = false;
        loop {
            // A command is out of the handlers while it is carried out:
            // what it sends is an event for them again.
            let act = self.with_handlers(|handlers, bot| handlers.next(bot, now));
            // What the handlers wrote while they made up their minds
            // comes before what the bot does about it.
            self.write_handler_lines();
            let Some(act) = act else {
                return acted;
            };
            acted = true;
            match act {
                Act::Command(job) => self.handler_job(job, now),
                Act::Raise(event) => self.fire(&event, now),
                Act::Look(object) => self.look_for(object, now),
                Act::Lookup(lookup) => self.look_up(lookup, now),
            }
        }
    }

    /// Whether there is a session to ask the grid through.
    fn in_session(&self) -> bool {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = &self.grid {
            return !grid.offline;
        }
        self.session.is_some()
    }

    /// What the bot knows of the avatars nearby (`$nearby.avatars`): on a
    /// session, and on the stand-in for one in tests.
    fn nearby_avatars(&self) -> Nearby {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = &self.grid {
            use commands::Grid;
            if grid.present().is_err() || !grid.avatars_known() {
                return Nearby::Unknown;
            }
            // The stand-in keeps restrictions of its own. Where the bot
            // keeps some, they are the ones in force, as on a session.
            let kept = self.rlv.in_force().filter(|kept| kept.count() > 0).or(grid.restrictions());
            return Nearby::of(kept, grid.avatars());
        }
        let Some(session) = &self.session else {
            return Nearby::Unknown;
        };
        if session.present().is_err() || !session.avatars_known() {
            return Nearby::Unknown;
        }
        Nearby::of(self.rlv.in_force(), session.avatars())
    }

    /// A lookup of the avatars nearby that is under way is answered once
    /// the bot knows the list, or fails once RLV hides it. True when it
    /// was.
    fn settle_nearby(&mut self, now: Instant) -> bool {
        use events::{Found, Lookup};
        if !self.wanted.waits(&Lookup::Nearby) {
            return false;
        }
        let outcome = match self.nearby_avatars() {
            Nearby::Unknown => return false,
            Nearby::Hidden(rule) => Err(nearby_hidden(&rule)),
            Nearby::Known(_) => Ok(Found::Listed),
        };
        self.wanted.answer(Lookup::Nearby, outcome, now)
    }

    /// Looks a value up for a handler (`Act::Lookup`). What the bot knows
    /// is the answer at once, without the grid; otherwise it asks, unless
    /// the same lookup is under way, and the answer comes in with what
    /// the bot takes in anyway. Without a session the lookup fails at
    /// once. The handler learns what came of it when it asks again.
    fn look_up(&mut self, lookup: events::Lookup, now: Instant) {
        use events::{Found, Lookup};
        // A list of the avatars nearby found lately is of the region the
        // avatar was in then, and of the restrictions then.
        if lookup == Lookup::Nearby && !matches!(self.nearby_avatars(), Nearby::Known(_)) {
            self.wanted.forget_found(&lookup);
        }
        // The names of a list found lately are of the elements it held
        // then: where one is wanting now, they are looked up again.
        if matches!(lookup, Lookup::FriendNames | Lookup::NearbyNames)
            && !self.names_wanting(lookup, now).is_ok_and(|wanting| wanting.is_empty())
        {
            self.wanted.forget_found(&lookup);
        }
        if !self.wanted.ask(lookup, now) {
            return;
        }
        // A text that is no name is no avatar's, and nothing is asked.
        if let Lookup::Avatar(name) = lookup {
            if name.is_none() {
                self.wanted.answer(lookup, Err(NO_AVATAR_NAME.to_string()), now);
                return;
            }
        }
        // Nor is it any group's.
        if let Lookup::GroupNamed(name) = lookup {
            if name.is_none() {
                self.wanted.answer(lookup, Err(NO_GROUP_NAME.to_string()), now);
                return;
            }
        }
        // Nor any object's.
        if let Lookup::ObjectNamed(name, _) = lookup {
            if name.is_none() {
                self.wanted.answer(lookup, Err(NO_OBJECT_NAME.to_string()), now);
                return;
            }
        }
        if !self.in_session() {
            self.wanted.answer(lookup, Err("there is no session".to_string()), now);
            return;
        }
        // The objects nearby and an object by its UUID are the object
        // scan's: `settle_objects` answers them.
        match lookup {
            Lookup::Objects(reach) => return self.ask_objects(reach, now),
            Lookup::Object(object) => return self.ask_object(object, now),
            Lookup::ObjectNamed(_, reach) | Lookup::ObjectOf(_, reach) => return self.ask_object_nearby(lookup, reach, now),
            _ => {}
        }
        let known = match lookup {
            Lookup::Names(id) => {
                let names = self.recorder.known(id, now).or_else(|| self.commands.names_of(id));
                names.filter(|names| !names.legacy.is_empty()).map(Found::Names)
            }
            Lookup::Group(id) => {
                let own = self
                    .commands
                    .group_names()
                    .into_iter()
                    .find(|(group, _)| *group == id)
                    .map(|(_, name)| name);
                own.or_else(|| self.told.groups.get(&id).cloned()).map(Found::Name)
            }
            Lookup::Experience(id) => self.told.experiences.get(&id).cloned().map(Found::Name),
            Lookup::Owner(object) => self.told.owners.get(&object).cloned().map(Found::Owner),
            // The login gives the friends.
            Lookup::Friends => Some(Found::Listed),
            Lookup::Groups => self.commands.groups_known().then_some(Found::Listed),
            Lookup::Nearby => match self.nearby_avatars() {
                Nearby::Known(_) => Some(Found::Listed),
                Nearby::Hidden(rule) => {
                    self.wanted.answer(lookup, Err(nearby_hidden(&rule)), now);
                    return;
                }
                Nearby::Unknown => None,
            },
            // The names the bot lacks are asked with those the message log
            // wants, and `settle_list_names` answers the lookup when the
            // last has come.
            Lookup::FriendNames | Lookup::NearbyNames => match self.names_wanting(lookup, now) {
                Ok(wanting) if wanting.is_empty() => Some(Found::Listed),
                Ok(wanting) => {
                    for id in wanting {
                        self.recorder.want(id, now);
                    }
                    None
                }
                Err(why) => {
                    self.wanted.answer(lookup, Err(why), now);
                    return;
                }
            },
            // A name a command resolved, or that of an avatar the grid
            // gave the names of.
            Lookup::Avatar(name) => self.named_avatar(name.as_str(), now).map(Found::Avatar),
            // One of the avatar's groups, or a group the grid named in
            // this session; two of the name are no answer.
            Lookup::GroupNamed(name) => match self.named_group(name) {
                Ok(group) => group.map(Found::Group),
                Err(why) => {
                    self.wanted.answer(lookup, Err(why), now);
                    return;
                }
            },
            // Answered above.
            Lookup::Objects(_) | Lookup::Object(_) | Lookup::ObjectNamed(..) | Lookup::ObjectOf(..) => None,
        };
        if let Some(found) = known {
            self.wanted.answer(lookup, Ok(found), now);
            return;
        }
        let asked = match lookup {
            // Asked with the names the message log wants.
            Lookup::Names(id) => {
                self.recorder.want(id, now);
                Ok(())
            }
            Lookup::Group(id) => on_simulator!(self, |commands, grid| {
                let _ = commands;
                grid.map_or(Err(session::NOT_CONNECTED.to_string()), |grid| grid.ask_group_profile(id, now))
            }),
            Lookup::Experience(id) => on_simulator!(self, |commands, grid| {
                let _ = commands;
                grid.map_or(Err(session::NOT_CONNECTED.to_string()), |grid| grid.ask_experience(id))
            }),
            Lookup::Owner(object) => on_simulator!(self, |commands, grid| {
                let _ = commands;
                grid.map_or(Err(session::NOT_CONNECTED.to_string()), |grid| grid.object_owner(object, now))
            }),
            // Nothing to ask: the grid lists the groups after a login by
            // itself, and `group_event` answers the lookup then; the
            // simulator lists the avatars of a region by itself, and
            // `settle_nearby` answers the lookup then. The friends are
            // answered above.
            Lookup::Friends | Lookup::Groups | Lookup::Nearby => Ok(()),
            Lookup::FriendNames | Lookup::NearbyNames => Ok(()),
            // Asked above.
            Lookup::Objects(_) | Lookup::Object(_) | Lookup::ObjectNamed(..) | Lookup::ObjectOf(..) => Ok(()),
            // The search a command makes, joined where one is under way;
            // `avatars_found` answers the lookup.
            Lookup::Avatar(name) => {
                let searched = on_simulator!(self, |commands, grid| {
                    grid.map_or(Err(session::NOT_CONNECTED.to_string()), |grid| {
                        commands.search_for(name.as_str(), grid, now)
                    })
                });
                // A search that came to nothing in time is no longer
                // waited for.
                let wanted = &self.wanted;
                self.name_searches.retain(|(_, searched)| wanted.waits(&Lookup::Avatar(*searched)));
                searched.map(|query| self.name_searches.push((query, name)))
            }
            // The search of the directory; `groups_found` answers the
            // lookup, or `settle_group_searches` fails it.
            Lookup::GroupNamed(name) => {
                self.group_queries += 1;
                let query = Uuid::from_u128(GROUP_QUERY_BASE | self.group_queries);
                let searched = on_simulator!(self, |commands, grid| {
                    let _ = commands;
                    grid.map_or(Err(session::NOT_CONNECTED.to_string()), |grid| {
                        grid.find_group(query, name.as_str(), now)
                    })
                });
                let wanted = &self.wanted;
                self.group_searches.retain(|search| wanted.waits(&Lookup::GroupNamed(search.name)));
                searched.map(|()| self.group_searches.push(GroupSearch { query, name, last: None }))
            }
        };
        if let Err(why) = asked {
            self.wanted.answer(lookup, Err(why), now);
        }
    }

    /// The lookup of the objects nearby within `reach`
    /// (`Lookup::Objects`): starts the object scan of the region, raises
    /// its distance where the reach is further, no further than the
    /// avatar sees, and looks at once. It fails at once for a reach that
    /// is no distance, and while the avatar is in no region or on its way
    /// out of one.
    fn ask_objects(&mut self, reach: events::Reach, now: Instant) {
        use events::{Lookup, Within};
        let lookup = Lookup::Objects(reach);
        let metres = match reach.within() {
            Within::Nowhere => {
                self.wanted.answer(lookup, Err(events::NO_REACH.to_string()), now);
                return;
            }
            Within::Region => None,
            Within::Metres(metres) => Some(f32::from(metres)),
        };
        let reached = on_simulator!(self, |commands, grid| {
            let _ = commands;
            grid.map_or(Err(session::NOT_CONNECTED.to_string()), |grid| reach_for_list(grid, metres, now))
        });
        match reached {
            Ok((region, listed)) => {
                self.objects.region = Some(self.objects.region.map_or(region, |known| known.max(region)));
                let asked = metres.unwrap_or(region);
                self.objects.lists.push((reach, listed, asked, now + lookup.limit()));
                self.objects.poll = Some(now);
                self.settle_objects(now);
            }
            Err(why) => {
                self.wanted.answer(lookup, Err(why), now);
            }
        }
    }

    /// The lookup of what the simulator has described of `object`
    /// (`Lookup::Object`): answered at once where it has described the
    /// object within the vision limit; otherwise the object scan is
    /// started, where it has not, and `settle_objects` looks for the
    /// object. No properties are asked for it.
    fn ask_object(&mut self, object: Uuid, now: Instant) {
        use events::{Found, Lookup};
        let lookup = Lookup::Object(object);
        let looked = on_simulator!(self, |commands, grid| {
            let _ = commands;
            grid.map_or(Err(session::NOT_CONNECTED.to_string()), |grid| {
                grid.present()?;
                match described(grid, object) {
                    Some(found) => Ok(Some(found)),
                    None => grid.reach(None, now).map(|_| None),
                }
            })
        });
        match looked {
            Ok(Some(found)) => {
                self.wanted.answer(lookup, Ok(Found::Described(found)), now);
            }
            Ok(None) => {
                self.objects.seeking.push(object);
                self.objects.poll = Some(now);
                self.settle_objects(now);
            }
            Err(why) => {
                self.wanted.answer(lookup, Err(why), now);
            }
        }
    }

    /// The lookup of an object nearby by a name or by a UUID within
    /// `reach` (`Lookup::ObjectNamed`, `Lookup::ObjectOf`): answered at
    /// once where the bot has the object, and the simulator is asked
    /// nothing then. Otherwise the object scan is started and its
    /// distance raised as for a list, and `settle_objects` looks for the
    /// object, asking for the properties it lacks. It fails at once for a
    /// reach that is no distance, and while the avatar is in no region or
    /// on its way out of one.
    fn ask_object_nearby(&mut self, lookup: events::Lookup, reach: events::Reach, now: Instant) {
        use events::{Found, Lookup, Within};
        let metres = match reach.within() {
            Within::Nowhere => {
                self.wanted.answer(lookup, Err(events::NO_REACH.to_string()), now);
                return;
            }
            Within::Region => None,
            Within::Metres(metres) => Some(f32::from(metres)),
        };
        if self.object_nearby(lookup).is_some() {
            self.wanted.answer(lookup, Ok(Found::Here), now);
            return;
        }
        let reached = on_simulator!(self, |commands, grid| {
            let _ = commands;
            grid.map_or(Err(session::NOT_CONNECTED.to_string()), |grid| reach_for_list(grid, metres, now))
        });
        match reached {
            Ok((region, listed)) => {
                self.objects.region = Some(self.objects.region.map_or(region, |known| known.max(region)));
                match lookup {
                    Lookup::ObjectNamed(name, reach) => self.objects.named.push((name, reach, listed)),
                    Lookup::ObjectOf(object, reach) => self.objects.prims.push((object, reach, listed)),
                    _ => return,
                }
                self.objects.poll = Some(now);
                self.settle_objects(now);
            }
            Err(why) => {
                self.wanted.answer(lookup, Err(why), now);
            }
        }
    }

    /// The object a lookup of an object nearby is for, as far as the bot
    /// has it: what the `View` gives for it.
    fn object_nearby(&self, lookup: events::Lookup) -> Option<events::Object> {
        use events::Lookup;
        match lookup {
            Lookup::ObjectNamed(name, reach) => handler::View::object_named(self, name, reach),
            Lookup::ObjectOf(object, reach) => handler::View::object_of(self, object, reach),
            _ => None,
        }
    }

    /// Looks at the lookups of the objects nearby and of an object under
    /// way, when it is time to, as a `scan` command is looked at: a list
    /// is answered once the surroundings have settled and every object of
    /// it has its properties, or at its time limit with what the bot
    /// knows, with a line in the operator log; an object once the
    /// simulator has described it, and it fails once the surroundings
    /// have settled without it. True when any was answered or failed.
    fn settle_objects(&mut self, now: Instant) -> bool {
        use events::{Found, Lookup};
        // Those that failed meanwhile are no longer looked at.
        let wanted = &self.wanted;
        self.objects.lists.retain(|(reach, ..)| wanted.waits(&Lookup::Objects(*reach)));
        self.objects.seeking.retain(|object| wanted.waits(&Lookup::Object(*object)));
        self.objects
            .named
            .retain(|(name, reach, _)| wanted.waits(&Lookup::ObjectNamed(*name, *reach)));
        self.objects
            .prims
            .retain(|(object, reach, _)| wanted.waits(&Lookup::ObjectOf(*object, *reach)));
        if !self.objects.waiting() {
            self.objects.poll = None;
            return false;
        }
        let late = self.objects.lists.iter().any(|(.., deadline)| now >= *deadline);
        if !late && self.objects.poll.is_some_and(|poll| now < poll) {
            return false;
        }
        // A lookup by a name looks at the list within its distance.
        let lists = self.objects.lists.iter().map(|(_, metres, ..)| *metres);
        let lists: Vec<f32> = lists.chain(self.objects.named.iter().map(|(.., metres)| *metres)).collect();
        let prims: Vec<(Uuid, f32)> = self.objects.prims.iter().map(|(object, _, metres)| (*object, *metres)).collect();
        let seeking = self.objects.seeking.clone();
        let seen = on_simulator!(self, |commands, grid| {
            let _ = commands;
            grid.map(|grid| look_at_objects(grid, &lists, &prims, &seeking, now))
        });
        // Without a session `drop_session` has failed them.
        let Some(mut seen) = seen else {
            return false;
        };
        let mut changed = false;
        let named_seen = seen.lists.split_off(self.objects.lists.len());
        for ((name, reach, metres), (complete, _)) in std::mem::take(&mut self.objects.named).into_iter().zip(named_seen) {
            let lookup = Lookup::ObjectNamed(name, reach);
            if self.object_nearby(lookup).is_some() {
                changed |= self.wanted.answer(lookup, Ok(Found::Here), now);
            } else if complete {
                changed |= self.wanted.answer(lookup, Err(no_object_named(&name, metres)), now);
            } else {
                self.objects.named.push((name, reach, metres));
            }
        }
        for ((object, reach, metres), described) in std::mem::take(&mut self.objects.prims).into_iter().zip(seen.prims) {
            let lookup = Lookup::ObjectOf(object, reach);
            if self.object_nearby(lookup).is_some() {
                changed |= self.wanted.answer(lookup, Ok(Found::Here), now);
            } else if !described && seen.settled {
                changed |= self.wanted.answer(lookup, Err(no_such_object(object, metres)), now);
            } else {
                self.objects.prims.push((object, reach, metres));
            }
        }
        for ((reach, metres, asked, deadline), (complete, unnamed)) in std::mem::take(&mut self.objects.lists).into_iter().zip(seen.lists) {
            if !complete && now < deadline {
                self.objects.lists.push((reach, metres, asked, deadline));
                continue;
            }
            if !complete {
                operator_line(&format!(
                    "handlers: the objects nearby within {metres} m listed with what is known: the simulator did not \
                     finish in {} s: {unnamed} without properties",
                    commands::SCAN_LIMIT.as_secs()
                ));
            }
            self.objects.reached = Some(self.objects.reached.map_or(asked, |reached| reached.max(asked)));
            changed |= self.wanted.answer(Lookup::Objects(reach), Ok(Found::Listed), now);
        }
        for (object, thing) in std::mem::take(&mut self.objects.seeking).into_iter().zip(seen.things) {
            let lookup = Lookup::Object(object);
            match thing {
                Some(found) => changed |= self.wanted.answer(lookup, Ok(Found::Described(found)), now),
                None if seen.settled => changed |= self.wanted.answer(lookup, Err(NOT_AROUND.to_string()), now),
                None => self.objects.seeking.push(object),
            }
        }
        self.objects.poll = self.objects.waiting().then(|| now + commands::SCAN_POLL);
        changed
    }

    /// The avatar left its region, entered another, or the session ended:
    /// the lookups of the objects nearby and of an object under way fail
    /// with `why`, and what they found is forgotten with the stay.
    fn objects_gone(&mut self, why: &str, now: Instant) {
        self.wanted.fail_objects(why, now);
        self.wanted.forget_objects();
        self.objects = ObjectsHere::default();
    }

    /// The objects nearby within `reach` as the `View` gives them, nearest
    /// first and by UUID where two are equally far: none where the list
    /// was not looked up in this stay, the avatar is in no region or on
    /// its way out of it, and for a reach that is no distance.
    fn objects_nearby(&self, reach: events::Reach) -> Option<Vec<events::Object>> {
        use events::Within;
        let region = self.objects.region?;
        let metres = match reach.within() {
            Within::Region => region,
            Within::Metres(metres) => f32::from(metres),
            Within::Nowhere => return None,
        };
        // Known as far as a lookup in this stay has listed, and no further:
        // a list further than that is looked up, which raises the scan.
        if self.objects.reached.is_none_or(|reached| metres > reached) {
            return None;
        }
        self.around(|around| self.list_objects(around, metres))
    }

    /// What `look` makes of the objects around the avatar: none while
    /// the avatar is in no region or on its way out of it.
    fn around<R>(&self, look: impl FnOnce(&Prims) -> R) -> Option<R> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = &self.grid {
            // A session is not present during a teleport; the stand-in
            // knows of none.
            grid.present().ok().filter(|_| !self.commands.teleporting())?;
            let kept = self.rlv.in_force().filter(|kept| kept.count() > 0).or(grid.restrictions());
            return Some(look(&Prims {
                sightings: grid.sightings(),
                thing: &|object| grid.thing(object),
                own: grid.own_id(),
                kept,
            }));
        }
        let session = self.session.as_ref()?;
        session.present().ok()?;
        let own = self.own_id()?;
        Some(look(&Prims {
            sightings: session.sightings(),
            thing: &|object| session.thing(object),
            own,
            kept: self.rlv.in_force(),
        }))
    }

    /// The elements of `$nearby.objects` among what is `around`: what the
    /// list reaches within `metres`, no further than the avatar sees, each
    /// with its name and its owner as the simulator gave them and what is
    /// described of it.
    fn list_objects(&self, around: &Prims, metres: f32) -> Vec<events::Object> {
        let limits = Limits::new(around.kept, None);
        let distance = limits.vision().map_or(metres, |vision| metres.min(vision));
        let query = scan::Query::nearby(around.own);
        let mut listed: Vec<&scan::Sighting> = around.sightings.iter().filter(|s| query.reachable(s, distance)).collect();
        listed.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.object.cmp(&b.object)));
        listed
            .into_iter()
            .map(|sighting| self.object_seen(around, &limits, sighting))
            .collect()
    }

    /// The object of `id` among what is `around`, whatever prim it is,
    /// as `View::object_of` gives it: none where the simulator has not
    /// described it within `metres` and as far as the avatar sees, or has
    /// not given its properties.
    fn prim_seen(&self, around: &Prims, id: Uuid, metres: f32) -> Option<events::Object> {
        let limits = Limits::new(around.kept, None);
        let distance = limits.vision().map_or(metres, |vision| metres.min(vision));
        let sighting = around.sightings.iter().find(|s| s.object == id)?;
        (sighting.properties.is_some() && sighting.distance <= distance).then(|| self.object_seen(around, &limits, sighting))
    }

    /// A prim the simulator has described, as an `Object` with its name
    /// and its owner as the simulator gave them and what is described of
    /// it. An owner the restrictions hide from the object scan is left
    /// out; the bot's own avatar and a group never are.
    fn object_seen(&self, around: &Prims, limits: &Limits, sighting: &scan::Sighting) -> events::Object {
        use events::{Described, Owner, Placement as Placed};
        let own = around.own;
        let owner = |properties: &udp::messages::Properties| {
            let (id, group) = scan::owner(properties);
            match group {
                true => Some(Owner::Group(self.group_with_name(id).unwrap_or_else(|| events::Group::new(id, "")))),
                false if id != own && limits.hides(id) => None,
                false => Some(Owner::Avatar(events::Avatar::new(
                    id,
                    "",
                    self.names_known(id, Instant::now()).as_ref(),
                ))),
            }
        };
        let placement = match sighting.attachment {
            false => Placed::InWorld,
            true => match (around.thing)(sighting.object).placement {
                session::Placement::Hud => Placed::Hud,
                session::Placement::WornBy(_) => Placed::WornBy,
                _ => Placed::Worn,
            },
        };
        events::Object {
            uuid: Some(sighting.object),
            name: sighting
                .properties
                .as_ref()
                .map_or_else(String::new, |properties| properties.name.clone()),
            owner: sighting.properties.as_ref().and_then(owner),
            claimed_owner: None,
            described: Some(Described {
                placement,
                distance: sighting.distance,
            }),
        }
    }

    /// How far a lookup of an object nearby within `reach` looks, as the
    /// `View` reads it: without a distance as far as the object scan in
    /// the region reaches, as the lookups found it, and as far as the
    /// simulator has described where none has; none for a reach that is
    /// no distance.
    fn reach_seen(&self, reach: events::Reach) -> Option<f32> {
        use events::Within;
        match reach.within() {
            Within::Region => Some(self.objects.region.unwrap_or(f32::INFINITY)),
            Within::Metres(metres) => Some(f32::from(metres)),
            Within::Nowhere => None,
        }
    }

    /// The names the bot has for an avatar: those the grid gave lately,
    /// or those of a party it knows.
    fn names_known(&self, id: Uuid, now: Instant) -> Option<names::Names> {
        self.recorder.known(id, now).or_else(|| self.commands.names_of(id))
    }

    /// The avatar of `name`, a full name in lower case, as far as the bot
    /// has it without asking: the one a command resolved the name to,
    /// or one whose legacy name the grid gave lately.
    fn named_avatar(&self, name: &str, now: Instant) -> Option<events::Avatar> {
        if let Some((id, proper)) = self.commands.resolved(name) {
            return Some(events::Avatar::new(id, &proper, self.names_known(id, now).as_ref()));
        }
        let (id, names) = self.recorder.named(name, now)?;
        Some(events::Avatar::new(id, "", Some(&names)))
    }

    /// The group whose name is `name`, as far as the bot has it without
    /// asking: one of the avatar's groups, or one whose name the grid
    /// gave in this session. Where two have the name, why there is none.
    fn named_group(&self, name: events::GroupName) -> Result<Option<events::Group>, String> {
        let own: Vec<(Uuid, String)> = self
            .commands
            .group_names()
            .into_iter()
            .filter(|(_, named)| name.is(named))
            .collect();
        let told: Vec<(Uuid, String)> = self
            .told
            .groups
            .iter()
            .filter(|(_, named)| name.is(named))
            .map(|(id, named)| (*id, named.clone()))
            .collect();
        for (found, whose) in [(own, "of the avatar's groups "), (told, "")] {
            match &found[..] {
                [] => continue,
                [(id, named)] => return Ok(Some(events::Group::new(*id, named))),
                more => return Err(format!("{} {whose}are named `{name}`", more.len())),
            }
        }
        Ok(None)
    }

    /// The group of `id` with its name, as far as the bot has it without
    /// asking.
    fn group_with_name(&self, id: Uuid) -> Option<events::Group> {
        let own = self.commands.group_names().into_iter().find(|(group, _)| *group == id);
        let name = own.map(|(_, name)| name).or_else(|| self.told.groups.get(&id).cloned())?;
        let group = events::Group::new(id, &name);
        group.name.is_some().then_some(group)
    }

    /// The avatar of `id` with its names, as far as the bot has them
    /// without asking.
    fn avatar_with_names(&self, id: Uuid, now: Instant) -> Option<events::Avatar> {
        let names = self.names_known(id, now).filter(|names| !names.legacy.is_empty())?;
        Some(events::Avatar::new(id, "", Some(&names)))
    }

    /// The UUIDs of the avatar's friends; `None` without a session.
    fn friend_ids(&self) -> Option<Vec<Uuid>> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = &self.grid {
            return (!grid.offline).then(|| grid.friends.ids());
        }
        Some(self.session.as_ref()?.friends().ids())
    }

    /// These avatars, in the order of their UUIDs, each with the names
    /// the bot has for it.
    fn avatars_named(&self, mut ids: Vec<Uuid>) -> Vec<events::Avatar> {
        ids.sort();
        let now = Instant::now();
        ids.into_iter()
            .map(|id| events::Avatar::new(id, "", self.names_known(id, now).as_ref()))
            .collect()
    }

    /// The elements whose names the lookup of the names of a list waits
    /// for: those the bot has no names for and the grid has not answered
    /// for lately. The reason it fails where the bot does not know the
    /// list.
    fn names_wanting(&self, lookup: events::Lookup, now: Instant) -> Result<Vec<Uuid>, String> {
        use events::Lookup;
        let ids = match lookup {
            Lookup::FriendNames => self.friend_ids().ok_or_else(|| "there is no session".to_string())?,
            Lookup::NearbyNames => match self.nearby_avatars() {
                Nearby::Known(ids) => ids,
                Nearby::Hidden(rule) => return Err(nearby_hidden(&rule)),
                Nearby::Unknown => return Err("the simulator has not listed the avatars in the region".to_string()),
            },
            _ => return Ok(Vec::new()),
        };
        let wanting = |id: &Uuid| !self.recorder.answered(*id, now) && self.commands.names_of(*id).is_none();
        Ok(ids.into_iter().filter(wanting).collect())
    }

    /// The lookups of the names of a list under way, looked at again
    /// after names came or failed: one is answered once no element is
    /// left wanting, and fails where the bot no longer knows the list.
    /// With `ask`, the names still wanting are asked for, an avatar that
    /// arrived meanwhile among them; after a failure they are not, and
    /// the time limit ends the lookup.
    fn settle_list_names(&mut self, ask: bool, now: Instant) -> Vec<(events::Lookup, events::Outcome)> {
        use events::{Found, Lookup};
        let mut answers = Vec::new();
        for lookup in [Lookup::FriendNames, Lookup::NearbyNames] {
            if !self.wanted.waits(&lookup) {
                continue;
            }
            match self.names_wanting(lookup, now) {
                Ok(wanting) if wanting.is_empty() => answers.push((lookup, Ok(Found::Listed))),
                Ok(wanting) if ask => {
                    for id in wanting {
                        self.recorder.want(id, now);
                    }
                }
                Ok(_) => {}
                Err(why) => answers.push((lookup, Err(why))),
            }
        }
        answers
    }

    /// The grid answered lookups a handler may wait for: the handlers go
    /// on where one did.
    fn answer_lookups(&mut self, answers: Vec<(events::Lookup, events::Outcome)>, now: Instant) {
        let mut waited = false;
        for (lookup, outcome) in answers {
            waited |= self.wanted.answer(lookup, outcome, now);
        }
        if waited {
            self.service_handlers(now);
        }
    }

    /// Writes the lines the handlers have for the operator log.
    fn write_handler_lines(&mut self) {
        for line in self.handlers.take_log() {
            info!("{line}");
            #[cfg(any(test, feature = "testing"))]
            {
                commands::logged(&line);
                self.handler_lines.push(line);
            }
        }
    }

    /// Carries out a command a handler gave as the handler's: held to
    /// the restrictions as its standing says, and never the exempt
    /// command of an override, which stays in place.
    fn handler_job(&mut self, job: Job, now: Instant) {
        let handler = job.handler.clone();
        let operators = matches!(job.standing, Standing::Operator { .. });
        match job.request {
            // Carried out as the command itself.
            Request::Spawn(request) => {
                let (spawned, answer) = mpsc::channel();
                let reply = job.reply;
                let job = Job {
                    request: *request,
                    reply: spawned,
                    ..job
                };
                self.carry_out_job(job, now);
                Bot::spawned(answer, &reply);
            }
            _ => self.carry_out_job(job, now),
        }
        // A command that moves the avatar says so whoever gave it.
        self.fire_moves((!operators).then_some(handler.as_str()), now);
        // A dialog it answered or ignored is an event too.
        self.fire_dialogs(now);
        // And so does one that says a line in a group.
        self.take_group_messages(now);
    }

    /// Looks for an object the simulator has not described, for a
    /// handler: starts the object scan in this region if it has not
    /// started.
    fn look_for(&mut self, object: Uuid, now: Instant) {
        // Whether it is known by now, the handler learns when it asks
        // about its step again.
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = self.grid.as_mut() {
            let _ = grid.look_for(object, now);
            return;
        }
        if let Some(session) = self.session.as_mut() {
            let _ = session.look_for(object, now);
        }
    }

    fn carry_out_job(&mut self, job: Job, now: Instant) {
        let Job {
            handler,
            request,
            reply,
            standing,
        } = job;
        // A handler pays, and pays a group's fee, only as `handler` in
        // `payments.perms` allows. A command of a run the operator began
        // is the operator's.
        let (origin, via) = match standing {
            Standing::Operator { page: true, via, .. } => (commands::Origin::Page, via),
            Standing::Operator { exempt: true, via, .. } => (commands::Origin::Exempt, via),
            Standing::Operator { via, .. } => (commands::Origin::Operator, via),
            standing => (commands::Origin::Handler(standing), Interface::Handler),
        };
        // A command a handler answers is offered to the handlers first,
        // as the operator's is, told that it is a handler's. The one
        // that gave it is among them, and declines.
        if let Some(answer) = self.with_handlers(|handlers, bot| handlers.command(&request, origin, bot, now)) {
            // The handler may have gone on without waiting.
            let _ = reply.send(match answer {
                Ok(answer) => Response::Ok(Some(answer)),
                Err(reason) => Response::Error(reason),
            });
            return;
        }
        if handlers_answer(&request) {
            let _ = reply.send(Response::Error(no_handler_answers(&request)));
            return;
        }
        if let Request::Ding { file, sinks } = request {
            return self.ding(origin, Some(handler), file, sinks, reply);
        }
        if matches!(request, Request::Pay { .. } | Request::Prices(_) | Request::Payees) {
            return self.money_command_as(origin, request, reply, via, now);
        }
        #[cfg(any(test, feature = "testing"))]
        if self.grid.is_some() {
            let sent = self.with_grid(|commands, grid| commands.handle_through(origin, via, request, reply, Some(grid), now));
            if let Some(sent) = sent.flatten() {
                self.record_sent(sent, now);
            }
            return;
        }
        let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
        if let Some(sent) = self.commands.handle_through(origin, via, request, reply, live.as_mut(), now) {
            self.record_sent(sent, now);
        }
    }

    /// Calls `call` with the commands and the stand-in for the
    /// simulator, if the bot is on one. The stand-in keeps restrictions
    /// of its own; where the bot keeps some, they are the ones in force
    /// meanwhile, as on a session.
    #[cfg(any(test, feature = "testing"))]
    fn with_grid<T>(&mut self, call: impl FnOnce(&mut Commands, &mut commands::testing::FakeGrid) -> T) -> Option<T> {
        let grid = self.grid.as_mut()?;
        let kept = self.rlv.in_force().filter(|kept| kept.count() > 0).cloned();
        let own = kept.map(|kept| std::mem::replace(&mut grid.kept, kept));
        let result = call(&mut self.commands, grid);
        if let Some(own) = own {
            grid.kept = own;
        }
        Some(result)
    }

    pub fn record(&mut self, channel: Channel, message: session::Message, now: Instant) {
        let received = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.recorder.push(channel, message, received, now);
    }

    /// Sends pending name lookups on their way and writes the messages
    /// whose names are settled.
    pub fn service_messages(&mut self) {
        self.take_transactions(Instant::now());
        // The simulator has not said yet whether it knows names: the
        // messages wait, and so do the requests, which give up by themselves.
        if let Some(url) = self.names_url.clone() {
            // The names the message log wants, and those of the owners of
            // objects that offered inventory.
            let mut ids = self.recorder.take_lookups();
            ids.extend(self.commands.take_name_lookups());
            let unanswered = match url {
                _ if ids.is_empty() => Vec::new(),
                None => ids,
                Some(url) => match self.name_lookups.send(Lookup { url, ids }) {
                    Ok(()) => Vec::new(),
                    Err(unsent) => unsent.0.ids,
                },
            };
            if !unanswered.is_empty() {
                self.names_failed(&unanswered, Instant::now());
            }
        }
        let now = Instant::now();
        let recorded = self.recorder.flush(now);
        self.write_recorded(recorded, now);
    }

    /// Hands what the recorder released to the logs and the modules.
    fn write_recorded(&mut self, recorded: Vec<Recorded>, now: Instant) {
        for recorded in recorded {
            match recorded {
                Recorded::Message(record) => {
                    self.logs.write(&record);
                    for module in &mut self.modules {
                        module.message(&record, now);
                    }
                }
                Recorded::Transaction(transaction) => {
                    self.logs.write_transaction(&transaction);
                    for module in &mut self.modules {
                        module.transaction(&transaction);
                    }
                }
                Recorded::Group(message) => {
                    self.logs.write_group(&message);
                    for module in &mut self.modules {
                        module.group_message(&message);
                    }
                }
            }
        }
    }

    /// Fires a `dialog` event for every dialog that began to wait since
    /// this was last called, and a `dialog_closed` event for every one
    /// that was answered or ignored, in the order it happened, and keeps
    /// each for the modules, which `pass_changes` tells. Returns whether
    /// any fired: whoever calls this lets the handlers go on afterwards.
    fn fire_dialogs(&mut self, now: Instant) -> bool {
        let taken = self.commands.take_dialog_events();
        let fired = !taken.is_empty();
        for event in taken {
            let time = wall_clock();
            let known = |id| self.recorder.known(id, now).or_else(|| self.commands.names_of(id));
            let fired = match &event {
                dialogs::Event::Began(dialog) => events::dialog(dialog, &known, time),
                dialogs::Event::Closed(dialog, closing, by) => events::dialog_closed(dialog, closing, *by, &known, time),
            };
            self.dialog_events.push(event);
            self.fire(&fired, now);
        }
        fired
    }

    /// The same, and the handlers go on.
    fn take_dialogs(&mut self, now: Instant) {
        if self.fire_dialogs(now) {
            self.service_handlers(now);
        }
    }

    /// Queues the transactions the payment commands recorded, each
    /// followed by its `money` event, and then the group messages; those
    /// of them that are events fire, and the handlers go on.
    fn take_transactions(&mut self, now: Instant) {
        let transactions = self.commands.take_transactions();
        let mut fired = !transactions.is_empty();
        if fired {
            let groups = self.commands.group_names();
            for (transaction, by) in transactions {
                // The event does not wait for a name the grid has yet to give.
                let known = |id| self.recorder.known(id, now).or_else(|| self.commands.names_of(id));
                let event = events::money(&transaction, by, &known, &groups);
                self.recorder.push_transaction(transaction, now);
                self.fire(&event, now);
            }
        }
        fired |= self.take_group_messages(now);
        if fired {
            self.service_handlers(now);
        }
    }

    /// Queues what the commands recorded and the bot has not taken yet,
    /// on the way out: no event fires, since nothing would carry out
    /// what a handler does about it.
    fn record_left(&mut self, now: Instant) {
        for (transaction, _) in self.commands.take_transactions() {
            self.recorder.push_transaction(transaction, now);
        }
        self.queue_group_records(now);
        self.commands.take_group_firing();
    }

    /// Queues the group messages the commands recorded for the message
    /// log, and then fires a `group` event for every one the avatar
    /// received and may read, and a `sent:group` event for every line a
    /// `group chat` command said. Returns whether any fired: whoever
    /// calls this lets the handlers go on afterwards.
    fn take_group_messages(&mut self, now: Instant) -> bool {
        self.queue_group_records(now);
        let mut fired = false;
        for firing in self.commands.take_group_firing() {
            // The event does not wait for a name the grid has yet to give.
            let known = |id| self.recorder.known(id, now).or_else(|| self.commands.names_of(id));
            let event = match &firing {
                commands::GroupFiring::Heard(heard) => events::group(heard, &known, wall_clock()),
                commands::GroupFiring::Said(said, origin) => Some(events::sent_group(said, *origin, wall_clock())),
            };
            if let Some(event) = event {
                self.fire(&event, now);
                fired = true;
            }
        }
        fired
    }

    /// Queues the group messages the commands recorded for the message log.
    fn queue_group_records(&mut self, now: Instant) {
        for mut message in self.commands.take_group_records() {
            // A line the bot said carries the avatar's own name.
            if message.kind == grouplog::Kind::ChatOut && message.avatar_name.is_empty() {
                message.avatar_name = format!("{} {}", self.config.first_name, self.config.last_name);
            }
            self.recorder.push_group(message, now);
        }
    }

    /// The grid named these avatars and does not know those: the message
    /// log and the requests that waited for a name go on.
    pub fn names_resolved(&mut self, found: Vec<(Uuid, names::Names)>, missing: Vec<Uuid>, now: Instant) {
        let mut answers: Vec<(events::Lookup, events::Outcome)> = Vec::new();
        for (id, names) in &found {
            answers.push((events::Lookup::Names(*id), Ok(events::Found::Names(names.clone()))));
        }
        for id in &missing {
            answers.push((events::Lookup::Names(*id), Err(format!("the grid knows no avatar {id}"))));
        }
        #[cfg(any(test, feature = "testing"))]
        if self.grid.is_some() {
            self.with_grid(|commands, grid| commands.names_resolved(&found, &missing, Some(grid), now));
            self.recorder.names_resolved(found, missing, now);
            self.take_arrivals(now);
            answers.extend(self.settle_list_names(true, now));
            return self.answer_lookups(answers, now);
        }
        let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
        self.commands.names_resolved(&found, &missing, live.as_mut(), now);
        self.recorder.names_resolved(found, missing, now);
        self.take_arrivals(now);
        answers.extend(self.settle_list_names(true, now));
        self.answer_lookups(answers, now);
    }

    /// A name lookup came to nothing.
    fn names_failed(&mut self, ids: &[Uuid], now: Instant) {
        let failed = |id: &Uuid| (events::Lookup::Names(*id), Err("the name lookup failed".to_string()));
        let mut answers: Vec<_> = ids.iter().map(failed).collect();
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = self.grid.as_mut() {
            self.commands.names_failed(ids, Some(grid), now);
            self.recorder.lookup_failed(ids);
            self.take_arrivals(now);
            answers.extend(self.settle_list_names(false, now));
            return self.answer_lookups(answers, now);
        }
        let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
        self.commands.names_failed(ids, live.as_mut(), now);
        self.recorder.lookup_failed(ids);
        self.take_arrivals(now);
        answers.extend(self.settle_list_names(false, now));
        self.answer_lookups(answers, now);
    }

    /// Writes every message still waiting for names; for use on the way out.
    pub fn flush_messages(&mut self) {
        let now = Instant::now();
        // A payment that waits for the grid is recorded as unconfirmed.
        self.commands.money_stop();
        self.record_left(now);
        let recorded = self.recorder.flush_all(now);
        self.write_recorded(recorded, now);
    }

    // ---------------------------------------------------------- modules

    /// Calls `call` with every module and the bot as a module sees it.
    /// The modules are out of the bot meanwhile: none can reach another.
    fn with_modules<T>(&mut self, call: impl FnOnce(&mut [Box<dyn Module>], &Bot) -> T) -> T {
        let mut modules = std::mem::take(&mut self.modules);
        let result = call(&mut modules, self);
        self.modules = modules;
        result
    }

    /// The modules' turn, once every turn of the main loop: the XMPP
    /// gateway's presence, the status for the open pages.
    pub fn turn_modules(&mut self) {
        self.with_modules(|modules, bot| {
            for module in modules {
                module.turn(bot);
            }
        });
    }

    /// An `xmpp` command, which is the XMPP gateway's to answer.
    fn xmpp_command(&mut self, request: XmppRequest) -> Result<String, String> {
        let answer = self.with_modules(|modules, bot| modules.iter_mut().find_map(|module| module.xmpp(&request, bot)));
        answer.unwrap_or_else(|| {
            let reason = "there is no XMPP gateway: the config has no `[xmpp]` table".to_string();
            if request != XmppRequest::Status {
                info!("control: xmpp refused: {reason}");
            }
            Err(reason)
        })
    }

    /// Tells the modules what changed since this was last called: the
    /// dialogs that began to wait and those that were closed, the
    /// avatar's groups, and that the dialogs or the requests that wait
    /// are not what they were.
    pub fn pass_changes(&mut self) {
        // The handlers have every dialog's event before the modules are
        // told of it; this one catches any the bot has not taken yet.
        self.take_dialogs(Instant::now());
        for event in std::mem::take(&mut self.dialog_events) {
            let change = match &event {
                dialogs::Event::Began(dialog) => Change::DialogBegan(dialog),
                dialogs::Event::Closed(dialog, closing, _) => Change::DialogClosed(dialog, closing),
            };
            self.tell_modules(&change);
        }
        if self.commands.take_groups_changed() {
            let groups = self.commands.group_names();
            self.tell_modules(&Change::Groups(&groups));
        }
        if self.commands.take_dialogs_changed() {
            self.tell_modules(&Change::Dialogs);
        }
        if self.commands.take_requests_changed() {
            self.tell_modules(&Change::Requests);
        }
        if self.handlers.take_changed() {
            self.tell_modules(&Change::Scripts);
        }
    }

    fn tell_modules(&mut self, change: &Change) {
        for module in &mut self.modules {
            module.changed(change);
        }
    }

    /// Something a module sent itself. A request that it makes of it is
    /// carried out as the control socket's are.
    fn module_event(&mut self, from: Interface, event: Box<dyn std::any::Any + Send>, now: Instant) -> Flow {
        let asked = self.with_modules(|modules, bot| {
            let module = modules.iter_mut().find(|module| module.interface() == from)?;
            module.event(event, bot)
        });
        let Some(Asked {
            request,
            reply,
            own,
            at_once,
        }) = asked
        else {
            return Flow::Continue;
        };
        let flow = self.control_as(request, reply, own, from, now);
        if let Some(module) = self.modules.iter_mut().find(|module| module.interface() == from) {
            module.answered();
        }
        if at_once {
            self.pass_changes();
        }
        flow
    }

    /// Hands the bot what plays a ding on this machine: without one, the
    /// sink `local` is refused.
    pub fn set_player(&mut self, player: Box<dyn ding::Player>) {
        self.player = Some(player);
    }

    /// `ding`: the file and every sink are checked before anything plays.
    /// With `local` the player is given the file first, and the rest
    /// waits for its word, or for its deadline; otherwise the ding is
    /// played and answered at once.
    fn ding(&mut self, origin: commands::Origin, handler: Option<String>, file: String, sinks: Vec<ding::Sink>, reply: Sender<Response>) {
        let path = match self.ding_checked(&file, &sinks) {
            Ok(path) => path,
            Err(reason) => return commands::refuse_from(origin, "ding", &reply, reason),
        };
        let Some(player) = self.player.as_mut().filter(|_| sinks.contains(&ding::Sink::Local)) else {
            return self.dinged(origin, handler.as_deref(), &file, &sinks, &reply);
        };
        self.ding_ids += 1;
        let id = self.ding_ids;
        self.dings.insert(
            id,
            WaitingDing {
                origin,
                handler,
                file,
                sinks,
                reply,
            },
        );
        player.play(path, ding::Done::new(self.events.clone(), id));
        // A device that hangs holds nobody up for long: the first word
        // on a ding is the one that counts.
        let (events, deadline) = (self.events.clone(), self.player_deadline);
        std::thread::spawn(move || {
            std::thread::sleep(deadline);
            let reason = format!("the audio device did not answer within {} seconds", deadline.as_secs());
            let _ = events.send(Event::Ding { id, result: Err(reason) });
        });
    }

    /// The file `ding` plays, where every sink named can be played on.
    fn ding_checked(&self, file: &str, sinks: &[ding::Sink]) -> Result<std::path::PathBuf, String> {
        let dir = self
            .config
            .sounds_dir
            .as_ref()
            .ok_or_else(|| "`ding` needs `sounds_dir` in the config: the directory of the sound files it plays".to_string())?;
        for sink in sinks {
            match sink {
                ding::Sink::Web if !self.modules.iter().any(|module| module.interface() == Interface::Web) => {
                    return Err("the sink `web` needs the web interface, and the config has no `[web]` table".to_string());
                }
                ding::Sink::Local if self.player.is_none() => {
                    return Err("the sink `local` needs local sounds, and this rslbot is built without them \
                         (the feature `local-sound`)"
                        .to_string());
                }
                _ => {}
            }
        }
        ding::sound_file(dir, file).map(|(path, _)| path)
    }

    /// The player's word on a ding, or its deadline: the first is the one
    /// that counts.
    fn ding_played(&mut self, id: u64, result: Result<(), String>) {
        let Some(WaitingDing {
            origin,
            handler,
            file,
            sinks,
            reply,
        }) = self.dings.remove(&id)
        else {
            return;
        };
        match result {
            Ok(()) => self.dinged(origin, handler.as_deref(), &file, &sinks, &reply),
            Err(reason) => commands::refuse_from(origin, "ding", &reply, format!("`{file}`: {reason}")),
        }
    }

    /// The ding plays on this machine if it is to: the pages are told,
    /// and whoever asked.
    fn dinged(&mut self, origin: commands::Origin, handler: Option<&str>, file: &str, sinks: &[ding::Sink], reply: &Sender<Response>) {
        if sinks.contains(&ding::Sink::Web) {
            for module in &mut self.modules {
                module.ding(file);
            }
        }
        let text = format!("dinged {file}: {}", ding::listed(sinks));
        // Every ding is written down: a handler's under its own name,
        // as its other lines are, though its other commands are not.
        match handler {
            Some(name) => operator_line(&format!("handler {name}: {text}")),
            None if !origin.quiet() => operator_line(&format!("control: {text}")),
            None => {}
        }
        let _ = reply.send(Response::Ok(Some(text)));
    }

    /// The bot is done: the gateway's addresses go offline, the pages'
    /// streams end.
    pub fn stop_modules(&mut self) {
        for module in &mut self.modules {
            module.stop();
        }
    }

    pub fn apply(&mut self, event: SessionEvent, now: Instant) -> Flow {
        match event {
            SessionEvent::RegionEntered(name) => {
                self.landed = false;
                // A stay begins: the first list of it fires nothing, even
                // one heard in this same pass.
                self.around = None;
                // What the lookups of objects found was of the region before.
                self.objects_gone("the avatar left the region", now);
                self.reconciler.region_entered(now);
                let held = self.placement.location.as_ref();
                match held.map(|held| reconciler::same_region(&held.region, &name)) {
                    None => info!("connected, in region \"{name}\""),
                    Some(true) => info!("connected, in region \"{name}\" (the target region)"),
                    Some(false) => info!("connected, in region \"{name}\" (not the target region)"),
                }
                self.commands.arrived(&name);
                self.commands.entered_region(now);
                self.ask_balance(now);
                let time = wall_clock();
                if std::mem::take(&mut self.logging_in) {
                    let region = name.clone();
                    let login = events::SessionKind::Login { region };
                    self.fire(&events::Event::Session(events::SessionChange { time, kind: login }), now);
                }
                let entered = events::RegionKind::Entered { region: name };
                self.fire_own(events::Event::Region(events::RegionChange { time, kind: entered }), now);
            }
            SessionEvent::Lost(reason) => {
                let delay = self.reconciler.session_lost(now);
                self.drop_session();
                if self.stopping {
                    info!("session lost while logging out: {reason}");
                    return Flow::Exit(EXIT_OK);
                }
                info!("session lost: {reason}; next login in {}", seconds(delay));
                let lost = events::SessionKind::Lost { reason };
                let time = wall_clock();
                self.fire_own(events::Event::Session(events::SessionChange { time, kind: lost }), now);
            }
            // What the seat is to the placement, and what follows from the
            // avatar standing, the handler that holds the placement says.
            SessionEvent::Seated(sat) => {
                self.commands.seated(sat.prim);
                self.seated = true;
                let seated = events::SitChangeKind::Seated {
                    object: sat.prim,
                    requested: sat.requested,
                };
                self.fire_sit(seated, now);
            }
            // The session says so after the avatar is first described in
            // a simulator, seated before or not: it stood up only when it
            // was seated.
            SessionEvent::Standing => {
                if std::mem::take(&mut self.seated) {
                    self.fire_sit(events::SitChangeKind::Stood, now);
                }
            }
            SessionEvent::SitFailed(reason) => {
                // A sit of the operator's is answered to the operator, and
                // a handler's to the handler, which says what it makes of
                // it.
                if !matches!(self.commands.sit_failed(&reason), Some(commands::Origin::Handler(_))) {
                    info!("sit failed: {reason}");
                }
                self.fire_sit(events::SitChangeKind::Failed { reason }, now);
            }
            SessionEvent::TeleportArrived => {
                info!("teleport arrived");
                self.landed = true;
                let region = self.session.as_ref().and_then(Session::region).unwrap_or_default().to_string();
                self.commands.arrived(&region);
                self.teleport_ended(None, now);
            }
            SessionEvent::TeleportFailed(reason) => {
                if !matches!(self.commands.teleport_failed(&reason), Some(commands::Origin::Handler(_))) {
                    info!("teleport failed: {reason}");
                }
                self.teleport_ended(Some(reason), now);
            }
            SessionEvent::TeleportOffer { from, name, lure, text } => {
                on_simulator!(self, |commands, grid| commands.teleport_offer(from, &name, lure, &text, grid, now));
                // One accepted for RLV moves the avatar as a command does.
                self.take_moves(now);
                self.service_handlers(now);
            }
            SessionEvent::InventoryOffer(offer) => {
                on_simulator!(self, |commands, grid| commands.inventory_offer(offer, grid, now));
            }
            // The bot keeps no list of what it gave: the answer is logged
            // and nothing else is done.
            SessionEvent::InventoryAnswer { from, name, accepted } => {
                let answer = if accepted { "accepted" } else { "declined" };
                operator_line(&format!("{name} <{from}> {answer} an inventory offer of the avatar's"));
            }
            SessionEvent::PermissionRequest {
                object,
                item,
                object_name,
                owner_name,
                permissions,
                experience,
            } => {
                on_simulator!(self, |commands, grid| {
                    commands.permission_request(object, item, &object_name, &owner_name, permissions, experience, grid, now)
                });
            }
            SessionEvent::FriendshipOffered {
                from,
                name,
                transaction,
                text,
            } => {
                on_simulator!(self, |commands, grid| commands.friendship_offered(
                    from,
                    &name,
                    transaction,
                    &text,
                    grid,
                    now
                ));
            }
            SessionEvent::Dialog(received) => {
                self.commands.dialog_received(received);
                self.take_dialogs(now);
            }
            SessionEvent::ObjectOwner {
                object,
                owner,
                group,
                name,
            } => {
                on_simulator!(self, |commands, grid| {
                    let mut grid = grid;
                    commands.object_owner(object, owner, group, grid.as_deref_mut(), now);
                    commands.pay_owner(object, owner, group, name.as_deref(), grid, now);
                });
                // No owner, or the group itself as the owner: a group, as
                // the commands read it.
                let found = match owner.is_nil() || owner == group {
                    true => events::Owner::Group(events::Group::new(group, "")),
                    false => {
                        let known = self.recorder.known(owner, now).or_else(|| self.commands.names_of(owner));
                        events::Owner::Avatar(events::Avatar::new(owner, "", known.as_ref()))
                    }
                };
                self.told.owners.insert(object, found.clone());
                self.answer_lookups(vec![(events::Lookup::Owner(object), Ok(events::Found::Owner(found)))], now);
            }
            SessionEvent::PayPrice { object, default, buttons } => {
                let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
                self.commands.pay_price(object, default, &buttons, live.as_mut(), now);
            }
            SessionEvent::Money {
                transaction,
                balance,
                success,
                description,
                info,
            } => {
                let own = self.inventory.agent;
                self.commands
                    .money_report(transaction, balance, success, &description, info.as_ref(), own);
                self.take_transactions(now);
            }
            SessionEvent::TeleportRequested { from, name, text } => {
                on_simulator!(self, |commands, grid| commands.teleport_requested(from, &name, &text, grid, now));
            }
            SessionEvent::Touched(object) => self.commands.touched(object),
            // What an object held ends with the object, in every mode.
            SessionEvent::ObjectGone(object) => self.rlv.object_gone(object),
            SessionEvent::RegionLeft { worn } => {
                self.rlv.region_left(&worn);
                // The avatars of the region left fire no `avatar:left`.
                self.around = None;
                self.objects_gone("the avatar left the region", now);
                let time = wall_clock();
                let left = events::RegionChange {
                    time,
                    kind: events::RegionKind::Left,
                };
                self.fire_own(events::Event::Region(left), now);
            }
            SessionEvent::Described(object) => self.looked_for(object, true, now),
            SessionEvent::NotDescribed(object) => self.looked_for(object, false, now),
            SessionEvent::TouchFailed(object) => {
                let reason = match &self.session {
                    Some(session) => session.unknown_object(object),
                    None => "the session was lost".to_string(),
                };
                self.commands.touch_failed(object, &reason);
            }
            SessionEvent::Alert(message) => {
                operator_line(&format!("simulator alert: {message}"));
                self.commands.alert(&message);
                let alert = events::Alert {
                    time: wall_clock(),
                    text: message,
                };
                self.fire_own(events::Event::Alert(alert), now);
            }
            SessionEvent::InventoryUrls(urls) => {
                if urls.descendents.is_none() || urls.items.is_none() {
                    debug!("the simulator has no inventory service");
                } else if !urls.outfit_service() {
                    debug!("the simulator has no outfit service: clothing cannot be changed here");
                }
                self.inventory.urls = Some(urls);
            }
            SessionEvent::Attached { item, point } => {
                // The touches that wait for it go on with the simulator.
                if !on_simulator!(self, |commands, grid| commands.attached(item, point, grid, now)) {
                    info!("attachment: item {item} is on {}", inventory::point_name(point));
                }
                // A new simulator shows again what the avatar wore in the
                // old one: that is nothing new.
                if self.worn.insert(item) {
                    self.fire_attachment(events::AttachmentKind::Attached, item, point, now);
                }
                // After the event of the object that completed the outfit.
                self.check_outfit(now);
            }
            SessionEvent::Detached { item, point } => {
                let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
                if !self.commands.detached(item, live.as_mut(), now) {
                    info!("attachment: item {item} is gone from {}", inventory::point_name(point));
                }
                if self.worn.remove(&item) {
                    self.fire_attachment(events::AttachmentKind::Detached, item, point, now);
                }
            }
            SessionEvent::AttachFailed(item) => {
                self.commands.attach_failed(item);
                // A restore given up on can end it.
                self.check_outfit(now);
            }
            SessionEvent::DetachFailed(item) => self.commands.detach_failed(item),
            SessionEvent::Chat(message) => self.chat_heard(message, now),
            SessionEvent::InstantMessage(message) => self.im_received(message, now),
            SessionEvent::DisplayNamesUrl(url) => {
                if url.is_none() {
                    debug!("the simulator has no display-name service");
                }
                self.names_url = Some(url);
            }
            SessionEvent::AvatarSearchUrl(url) => {
                if url.is_none() {
                    debug!("the simulator has no avatar search service");
                }
                self.lookups.search_url = url;
            }
            SessionEvent::AvatarsFound { query, avatars } => self.avatars_found(query, &avatars, now),
            SessionEvent::GroupsFound { query, groups } => self.groups_found(query, &groups, now),
            SessionEvent::ProfilesUrl(url) => {
                if url.is_none() {
                    debug!("the simulator has no profile service");
                }
                self.lookups.profile_url = url;
            }
            SessionEvent::Profile(profile) => self.commands.profile_received(profile),
            event @ (SessionEvent::Groups(_)
            | SessionEvent::GroupDropped(_)
            | SessionEvent::ActiveGroup { .. }
            | SessionEvent::GroupProfile(_)
            | SessionEvent::Joined { .. }
            | SessionEvent::Left { .. }
            | SessionEvent::GroupInvitation { .. }
            | SessionEvent::GroupSessionOffered(_)
            | SessionEvent::GroupChat { .. }
            | SessionEvent::GroupNotice { .. }
            | SessionEvent::GroupSession { .. }) => self.group_event(event, now),
            SessionEvent::ChatSessionsUrl(url) => {
                if url.is_none() {
                    debug!("the simulator has no service for taking chat sessions up");
                }
                self.lookups.chat_sessions_url = url;
            }
            SessionEvent::ExperiencesUrl(url) => {
                if url.is_none() {
                    debug!("the simulator has no service that names experiences");
                }
                self.lookups.experience_url = url;
            }
            SessionEvent::FriendshipEnded(id) => {
                operator_line(&format!("{id} ended the friendship with the avatar"));
                self.fire_friend(events::FriendKind::Ended, id, now);
            }
            SessionEvent::FriendshipBegun(id) => {
                operator_line(&format!("{id} accepted the avatar's offer of friendship"));
                self.fire_friend(events::FriendKind::Begun, id, now);
            }
            SessionEvent::FriendOnline(id) => self.fire_friend(events::FriendKind::Online, id, now),
            SessionEvent::FriendOffline(id) => self.fire_friend(events::FriendKind::Offline, id, now),
            SessionEvent::LoggedOut => {
                info!("logged out");
                return Flow::Exit(EXIT_OK);
            }
        }
        Flow::Continue
    }

    /// Fires one of the events of what happened to the avatar itself,
    /// and the handlers go on. They fire whatever caused it.
    fn fire_own(&mut self, event: events::Event, now: Instant) {
        self.fire(&event, now);
        self.service_handlers(now);
    }

    /// A sit was confirmed or failed, or the avatar stood up.
    fn fire_sit(&mut self, kind: events::SitChangeKind, now: Instant) {
        let time = wall_clock();
        self.fire_own(events::Event::Sit(events::SitChange { time, kind }), now);
    }

    /// An item came on the avatar or went from it.
    fn fire_attachment(&mut self, kind: events::AttachmentKind, item: Uuid, point: u8, now: Instant) {
        let change = events::AttachmentChange {
            time: wall_clock(),
            kind,
            item,
            point,
        };
        self.fire_own(events::Event::Attachment(change), now);
    }

    /// A friendship began or ended, or a friend came online or went
    /// offline. The event does not wait for a name the grid has yet to
    /// give.
    fn fire_friend(&mut self, kind: events::FriendKind, id: Uuid, now: Instant) {
        let change = events::FriendChange {
            time: wall_clock(),
            kind,
            avatar: self.avatar_known(id, now),
        };
        self.fire_own(events::Event::Friend(change), now);
    }

    /// Another avatar, with the names the bot knows of it already: an
    /// event that carries it does not wait for the grid to give them.
    fn avatar_known(&self, id: Uuid, now: Instant) -> events::Avatar {
        let known = self.recorder.known(id, now).or_else(|| self.commands.names_of(id));
        events::Avatar::new(id, "", known.as_ref())
    }

    /// A teleport ended, whoever asked for it: inside the region when it
    /// did not fail. An arrival in another region shows in the avatar's
    /// state.
    fn teleport_ended(&mut self, failed: Option<String>, now: Instant) {
        let time = wall_clock();
        self.fire(&events::Event::Teleport(events::TeleportEnded { time, failed }), now);
        self.service_handlers(now);
    }

    /// What the grid says about the avatar's groups, group chat, notices
    /// and invitations. Group messages are recorded, and those the
    /// avatar may read are events for the handlers: the bot answers
    /// none by itself.
    fn group_event(&mut self, event: SessionEvent, now: Instant) {
        // A group's profile names the group for a handler that waits.
        let named = match &event {
            SessionEvent::GroupProfile(profile) => Some((profile.id, profile.name.clone())),
            _ => None,
        };
        if let Some((group, name)) = &named {
            self.told.groups.insert(*group, name.clone());
        }
        let mut answers: Vec<_> = named
            .map(|(group, name)| (events::Lookup::Group(group), Ok(events::Found::Name(name))))
            .into_iter()
            .collect();
        // The list of the avatar's groups is what the lookup of `$groups`
        // waits for: answered once it is taken in.
        if let SessionEvent::Groups(_) = &event {
            answers.push((events::Lookup::Groups, Ok(events::Found::Listed)));
        }
        #[cfg(any(test, feature = "testing"))]
        if self.grid.is_some() {
            self.with_grid(|commands, grid| Bot::group_event_on(commands, Some(grid), event, now));
            self.take_transactions(now);
            return self.answer_lookups(answers, now);
        }
        let mut live = live(&mut self.session, &self.lookups, &self.inventory, &self.rlv);
        Bot::group_event_on(&mut self.commands, live.as_mut(), event, now);
        self.take_transactions(now);
        self.answer_lookups(answers, now);
    }

    fn group_event_on<G: Grid>(commands: &mut Commands, grid: Option<&mut G>, event: SessionEvent, now: Instant) {
        match event {
            SessionEvent::Groups(list) => commands.groups_listed(list, grid, now),
            SessionEvent::GroupDropped(group) => commands.group_dropped(group, now),
            SessionEvent::ActiveGroup { group, title, name } => commands.active_group(group, &title, &name),
            SessionEvent::GroupProfile(profile) => commands.group_profile(profile, grid, now),
            SessionEvent::Joined { group, success } => commands.joined(group, success, now),
            SessionEvent::Left { group, success } => commands.left(group, success, now),
            SessionEvent::GroupInvitation {
                group,
                id,
                inviter,
                fee,
                text,
            } => {
                debug!("invitation from {inviter} into the group {group}: {text}");
                commands.group_invitation(group, id, &inviter, fee, grid, now);
            }
            SessionEvent::GroupSessionOffered(session) => commands.session_offered(session, grid),
            SessionEvent::GroupChat { session, from, name, text } => commands.group_line(session, from, &name, &text, grid),
            SessionEvent::GroupNotice {
                group,
                sender,
                name,
                text,
                bucket,
                sent_at,
            } => commands.group_notice(group, sender, &name, &text, &bucket, sent_at),
            SessionEvent::GroupSession { group, ok, error } => commands.group_session(group, ok, &error, grid, now),
            _ => {}
        }
    }

    /// Runs timers and applies whatever the session has to report, and
    /// then looks at the avatar's state: also without a session, which is
    /// how a lost one is seen.
    fn service_session(&mut self) -> Flow {
        let now = Instant::now();
        self.follow_simulator();
        if let Some(session) = &mut self.session {
            session.tick(now);
            for event in session.take_events() {
                if let Flow::Exit(code) = self.apply(event, now) {
                    return Flow::Exit(code);
                }
            }
            self.rlv_waiting(now);
        }
        // The requests that began to wait with what the session told.
        self.take_arrivals(now);
        self.look_at_state(now);
        self.look_at_nearby(now);
        // The simulator may have listed the region's avatars, which a
        // handler may wait for.
        if self.settle_nearby(now) {
            self.service_handlers(now);
        }
        Flow::Continue
    }

    /// The avatar's state as it is now: none while there is no session,
    /// and until the avatar has entered a region.
    fn avatar_state(&self) -> Option<events::AvatarState> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(world) = &self.world {
            let here = world.here();
            let (reported, placed) = (world.reported(), world.seat_placed());
            let state = events::avatar_state(
                &here.region,
                Some(here.position),
                reported,
                placed,
                world.sitting(),
                &world.seat_name(),
            );
            return Some(state);
        }
        let session = self.session.as_ref()?;
        let region = session.region()?;
        let raw = session.raw_position();
        let (sitting, placed) = after_landing(self.landed, raw, session.sitting(), session.seat_frame_known());
        Some(events::avatar_state(
            region,
            session.position(),
            raw,
            placed,
            sitting,
            session.seat_name().unwrap_or_default(),
        ))
    }

    /// Fires `state` when the avatar's state is not what it was at the
    /// last look, whatever changed it. However many updates the simulator
    /// sent in between, that is one event.
    fn look_at_state(&mut self, now: Instant) {
        // The simulator has reported the avatar again: its seat, or none,
        // is what that report says.
        if self.session.as_ref().is_none_or(|session| session.raw_position().is_some()) {
            self.landed = false;
        }
        let state = self.avatar_state();
        if state == self.state || between_simulators(&state, &self.state, self.session.is_some()) {
            return;
        }
        let old = std::mem::replace(&mut self.state, state.clone());
        let time = wall_clock();
        let event = events::Event::State(events::StateChange { time, state, old });
        self.fire(&event, now);
        self.service_handlers(now);
    }

    /// Fires `avatar:left` for each avatar that the list of the region's
    /// avatars held when the bot last knew it in this stay and holds no
    /// longer, then `avatar:arrived` for each it holds now and did not
    /// then, each kind in the order of the UUIDs. While the list is
    /// unknown or hidden by RLV the one last known is kept, and the first
    /// list of a stay is only taken in.
    fn look_at_nearby(&mut self, now: Instant) {
        let Nearby::Known(mut listed) = self.nearby_avatars() else {
            return;
        };
        let own = self.own_id();
        listed.retain(|id| Some(*id) != own);
        listed.sort();
        listed.dedup();
        let Some(before) = self.around.replace(listed.clone()) else {
            return;
        };
        let left = before
            .iter()
            .filter(|id| !listed.contains(id))
            .map(|id| (events::NearbyKind::Left, *id));
        let arrived = listed
            .iter()
            .filter(|id| !before.contains(id))
            .map(|id| (events::NearbyKind::Arrived, *id));
        let changes: Vec<_> = left.chain(arrived).collect();
        if changes.is_empty() {
            return;
        }
        let time = wall_clock();
        for (kind, id) in changes {
            let avatar = self.avatar_known(id, now);
            self.fire(&events::Event::Nearby(events::NearbyChange { time, kind, avatar }), now);
        }
        self.service_handlers(now);
    }

    /// The avatar's state as a handler is shown it: none while the
    /// avatar is in the middle of a teleport or a logout.
    fn present_state(&self) -> Option<events::AvatarState> {
        #[cfg(any(test, feature = "testing"))]
        if self.world.is_some() {
            return self.avatar_state();
        }
        self.session.as_ref().filter(|session| session.present().is_ok())?;
        self.avatar_state()
    }

    /// The earliest moment something the bot keeps wants looking at:
    /// the session, the message log, a command that waits, or a handler
    /// that asked to be asked again.
    fn next_deadline(&self) -> Option<Instant> {
        let session = self.session.as_ref().map(Session::next_deadline);
        let deadlines = [
            session,
            self.recorder.next_deadline(),
            self.commands.next_deadline(),
            self.wanted.next_deadline(),
            self.group_searches
                .iter()
                .filter_map(|search| search.last)
                .min()
                .map(|last| last + GROUP_SEARCH_SETTLE),
            self.handlers.deadline(),
            self.script_mail.earliest(),
            self.objects.poll,
        ];
        deadlines.into_iter().flatten().min()
    }

    /// Whether to log in now, after the handlers have had their say:
    /// what a handler has to tell at the start, the placement that is
    /// held among it, is known before the first login.
    fn decide(&mut self, now: Instant) -> Decision {
        self.service_handlers(now);
        let start = match self.placement.location {
            Some(_) => login::Start::Target,
            None => config_start(&self.config),
        };
        self.reconciler.decide(start, self.manual, now)
    }

    /// Logs in when it is time to. Returns when to look again.
    fn reconcile(&mut self) -> Result<Option<Instant>, i32> {
        loop {
            match self.decide(Instant::now()) {
                Decision::Wait(until) => return Ok(until),
                Decision::Exit { code, message } => {
                    info!("giving up: {message}");
                    return Err(code);
                }
                Decision::Login(start) => {
                    self.reconciler.started(start);
                    self.login(start);
                }
            }
        }
    }

    fn stop(&mut self) -> Flow {
        if self.stopping {
            return Flow::Exit(EXIT_OK);
        }
        self.stopping = true;
        // A sleep of the startup script ends with the bot. Its own `quit`
        // finds the script's task out: it ends the script itself.
        self.script_task = None;
        // A payment that waits for the grid is answered, and recorded as
        // unconfirmed, while whoever sent it can still be told.
        self.commands.money_stop();
        self.take_transactions(Instant::now());
        match &mut self.session {
            Some(session) => {
                info!("stop requested; logging out");
                session.start_logout(Instant::now());
                self.rlv.forget_waiting();
                self.rlv.session_ended();
                Flow::Continue
            }
            None => {
                info!("stop requested");
                Flow::Exit(EXIT_OK)
            }
        }
    }

    pub fn handle(&mut self, event: Event) -> Flow {
        let now = Instant::now();
        match (event, &mut self.session) {
            (Event::Signal, _) => return self.stop(),
            (Event::Control { request, reply }, _) => return self.control(request, reply, now),
            (Event::Module { from, event }, _) => return self.module_event(from, event, now),
            (Event::Ding { id, result }, _) => self.ding_played(id, result),
            (Event::Net(NetEvent::AvatarsFound { query, avatars }), _) => self.avatars_found(query, &avatars, now),
            (Event::Net(NetEvent::AvatarSearchFailed { query, reason }), _) => self.avatar_search_failed(query, &reason, now),
            (Event::Net(NetEvent::Datagram { generation, data }), Some(session)) => session.handle_datagram(generation, &data, now),
            (Event::Net(NetEvent::Caps { generation, event }), Some(session)) => session.handle_caps(generation, event, now),
            (Event::Net(NetEvent::Names { found, missing }), _) => self.names_resolved(found, missing, now),
            (Event::Net(NetEvent::NamesFailed(ids)), _) => self.names_failed(&ids, now),
            (Event::Net(NetEvent::ExperienceNamed { id, name }), _) => {
                on_simulator!(self, |commands, grid| commands.experience_named(id, name.as_deref(), grid, now));
                self.take_arrivals(now);
                let outcome = match name {
                    Some(name) => {
                        self.told.experiences.insert(id, name.clone());
                        Ok(events::Found::Name(name))
                    }
                    None => Err(format!("the grid did not name the experience {id}")),
                };
                self.answer_lookups(vec![(events::Lookup::Experience(id), outcome)], now);
            }
            (Event::Net(NetEvent::Profile { result: Ok(profile), .. }), _) => self.commands.profile_received(profile),
            (Event::Net(NetEvent::Profile { id, result: Err(reason) }), _) => self.commands.profile_failed(id, &reason),
            // An answer about another simulator's inventory service is of
            // no use: the commands that asked were told so.
            (Event::Net(NetEvent::Inventory { generation, .. }), Some(session)) if generation != session.generation() => {}
            (Event::Net(NetEvent::Inventory { id, result, .. }), _) => {
                on_simulator!(self, |commands, grid| commands.inventory_answer(id, result, grid, now));
                self.take_arrivals(now);
                // The Current Outfit folder's answer can complete it.
                self.fire_outfit(now);
            }
            // Left over from a session that is already gone.
            (_, None) => {}
        }
        Flow::Continue
    }
}

/// Whether the avatar is on its way from one simulator to the next: the
/// session has no region to name, though it had one and has not ended.
/// The avatar's state is then the one it had until it has entered the
/// next region: it has none only without a session, and from a login
/// until it has entered a region.
fn between_simulators(state: &Option<events::AvatarState>, last: &Option<events::AvatarState>, in_session: bool) -> bool {
    in_session && state.is_none() && last.is_some()
}

/// Whether a command is one only a handler answers: the bot does not
/// carry it out itself.
fn handlers_answer(request: &Request) -> bool {
    matches!(
        request,
        Request::Persist { .. }
            | Request::Home
            | Request::Autoreply(_)
            | Request::Handler(_)
            | Request::Global(_)
            | Request::Perms(PermsRequest::Autoaccept { .. } | PermsRequest::Revoke { .. } | PermsRequest::Status)
    )
}

/// The refusal of a command only a handler answers when none does.
fn no_handler_answers(request: &Request) -> String {
    format!(
        "`{}` is a command of a handler, and this bot has no handler that answers it",
        request.name()
    )
}

/// How the avatar sits and whether its position is the place it is at,
/// as a session tells both, corrected for a teleport inside the region
/// that has just arrived: a teleport takes the avatar off its seat, and
/// until the simulator reports the avatar again (`raw` is its last
/// report) the session still has it on the seat it left.
fn after_landing(landed: bool, raw: Option<Vector3>, sitting: persist::Sitting, seat_placed: bool) -> (persist::Sitting, bool) {
    match landed && raw.is_none() {
        true => (persist::Sitting::Standing, true),
        false => (sitting, seat_placed),
    }
}

/// Where the avatar is and how it sits, as far as a step's verdict needs
/// it.
struct Surroundings {
    region: Option<String>,
    position: Option<Vector3>,
    sitting: Sitting,
}

/// What RLV says of a step a handler means to give as a command with
/// `standing`, by the restrictions `kept`. `thing` tells what the
/// simulator has said of an object.
fn own_verdict(
    kept: Option<&Restrictions>,
    around: &Surroundings,
    thing: &dyn Fn(Uuid) -> session::Thing,
    step: &handler::Step,
    standing: Standing,
    overridden: PersistOverride,
) -> handler::Verdict {
    let limits = || commands::Origin::Handler(standing).limits(kept);
    let (own, look) = match step {
        handler::Step::Teleport(Location { region, position }) => {
            let here = around.region.as_deref().is_some_and(|here| reconciler::same_region(here, region));
            let apart = |from: Vector3| [0, 1, 2].map(|i| (position[i] - from[i]).powi(2)).iter().sum::<f32>().sqrt();
            // From a place that is not known, any place is far.
            let local = here.then(|| around.position.map_or(f32::INFINITY, apart));
            (OwnStep::Teleport { local }, false)
        }
        handler::Step::Sit(object) => {
            let thing = thing(*object);
            // A seat the simulator has not described may be near enough
            // once it is.
            let look = matches!(limits().sit_on(around.sitting, &thing), Check::LookFirst(_));
            (OwnStep::Sit { distance: thing.distance }, look)
        }
        handler::Step::SitGround => (OwnStep::SitGround, false),
        handler::Step::Stand => (OwnStep::Stand, false),
    };
    match rlv::own_step(limits(), around.sitting, own, overridden) {
        Verdict::Go => handler::Verdict::Go,
        Verdict::LetThrough(refusal) => handler::Verdict::LetThrough(refusal.short()),
        Verdict::HeldBack(refusal) => handler::Verdict::HeldBack {
            why: refusal.short(),
            look,
        },
    }
}

/// What the lookups of the objects nearby have made of one stay in a
/// region: forgotten when the avatar leaves it or the session ends.
#[derive(Debug, Default)]
struct ObjectsHere {
    /// How far the lookups of a list answered since the avatar entered
    /// the region were asked to list, the furthest of them: the `View`
    /// gives the list within that distance, and not where none was
    /// answered.
    reached: Option<f32>,
    /// How far the object scan in the region reaches, as the lookups
    /// found it: what `$nearby.objects` holds without a distance.
    region: Option<f32>,
    /// The lookups of a list under way: their reach, the metres they
    /// list within, no further than the avatar sees, the metres they were
    /// asked for, and when they are answered with what is known.
    lists: Vec<(events::Reach, f32, f32, Instant)>,
    /// The lookups of an object under way.
    seeking: Vec<Uuid>,
    /// The lookups of an object nearby by a name under way: the name,
    /// the reach, and the metres they look within, no further than the
    /// avatar sees.
    named: Vec<(events::ObjectName, events::Reach, f32)>,
    /// The lookups of an object nearby by a UUID under way, likewise.
    prims: Vec<(Uuid, events::Reach, f32)>,
    /// When those under way are looked at next.
    poll: Option<Instant>,
}

impl ObjectsHere {
    /// Whether a lookup is under way.
    fn waiting(&self) -> bool {
        !(self.lists.is_empty() && self.seeking.is_empty() && self.named.is_empty() && self.prims.is_empty())
    }
}

/// What the simulator has described around the avatar, as the `View`
/// reads it: the prims, what is described of an object, the bot's own
/// avatar, and the restrictions in force.
struct Prims<'a> {
    sightings: Vec<scan::Sighting>,
    thing: &'a dyn Fn(Uuid) -> session::Thing,
    own: Uuid,
    kept: Option<&'a Restrictions>,
}

/// What a look at the objects around the avatar found, for the lookups
/// under way.
struct ObjectsSeen {
    /// For each lookup of a list: whether it is complete, and how many of
    /// its objects are without properties.
    lists: Vec<(bool, usize)>,
    /// For each lookup of an object: what the simulator has described of
    /// it within the vision limit.
    things: Vec<Option<events::Described>>,
    /// For each lookup of an object nearby by a UUID: whether the
    /// simulator has described it within the distance.
    prims: Vec<bool>,
    /// The surroundings have settled.
    settled: bool,
}

/// What the bot knows of the avatars in the avatar's region.
#[derive(Debug, Clone, PartialEq)]
enum Nearby {
    /// There is no session; the avatar is not in a region, or is on its
    /// way out of it; or the simulator has not listed the region's
    /// avatars since the avatar entered it.
    Unknown,
    /// RLV hides the list, by this restriction: `shownearby`, or one
    /// that hides an avatar the list would hold.
    Hidden(String),
    /// The other avatars in the region, as the simulator last told.
    Known(Vec<Uuid>),
}

impl Nearby {
    /// The list of `avatars`, the bot's own left out, as the restrictions
    /// in force let it be known: every holder's, as for what the bot does
    /// by itself, so that an override exempts nothing of it. The list is
    /// hidden whole, never given without the hidden ones.
    fn of(kept: Option<&Restrictions>, avatars: Vec<avatars::Seen>) -> Nearby {
        let limits = Limits::new(kept, None);
        if let Err(refusal) = limits.nearby() {
            return Nearby::Hidden(refusal.rule);
        }
        if let Some(refusal) = avatars.iter().find_map(|seen| limits.hidden_by(seen.id)) {
            return Nearby::Hidden(refusal.rule);
        }
        Nearby::Known(avatars.into_iter().map(|seen| seen.id).collect())
    }
}

/// Why the lookup of an object failed that the simulator did not describe.
const NOT_AROUND: &str = "the simulator has described no such object within the distance of the object scan";

/// What the simulator has described of `object`, as far as the avatar
/// sees: none for one it has not described, and for one beyond the
/// vision limit.
fn described<G: Grid + ?Sized>(grid: &G, object: Uuid) -> Option<events::Described> {
    let thing = grid.thing(object);
    let placement = events::Placement::of(&thing.placement)?;
    let distance = thing.distance?;
    let vision = Limits::new(grid.restrictions(), None).vision();
    vision
        .is_none_or(|vision| distance <= vision)
        .then_some(events::Described { placement, distance })
}

/// Makes ready for a lookup of the objects nearby within `metres`, or as
/// far as the object scan in the region reaches: starts the scan, and
/// raises its distance where `metres` is further, to no further than the
/// avatar sees. Gives how far the scan in the region reaches then, and
/// how far the lookup lists.
fn reach_for_list<G: Grid + ?Sized>(grid: &mut G, metres: Option<f32>, now: Instant) -> Result<(f32, f32), String> {
    grid.present()?;
    let vision = Limits::new(grid.restrictions(), None).vision();
    let mut region = grid.reach(None, now)?;
    let wanted = metres.unwrap_or(region);
    let wanted = vision.map_or(wanted, |vision| wanted.min(vision));
    if wanted > region {
        region = grid.reach(Some(wanted), now)?;
    }
    Ok((region, wanted))
}

/// A look at the objects around the avatar for the lookups under way:
/// the lists within these distances, whose properties are asked for,
/// these prims within these distances, whose properties are asked for
/// where they lack them, and these objects.
fn look_at_objects<G: Grid + ?Sized>(grid: &mut G, lists: &[f32], prims: &[(Uuid, f32)], seeking: &[Uuid], now: Instant) -> ObjectsSeen {
    let settled = now >= grid.settled_at();
    let query = scan::Query::nearby(grid.own_id());
    let lists = lists
        .iter()
        .map(|metres| {
            let (_, unnamed) = commands::reach_objects(grid, &query, *metres, now);
            (settled && unnamed == 0, unnamed)
        })
        .collect();
    let sightings = match prims.is_empty() {
        true => Vec::new(),
        false => grid.sightings(),
    };
    let prims = prims
        .iter()
        .map(|(object, metres)| {
            let Some(sighting) = sightings.iter().find(|s| s.object == *object && s.distance <= *metres) else {
                return false;
            };
            if sighting.properties.is_none() {
                grid.ask_properties(&[sighting.local_id], now);
            }
            true
        })
        .collect();
    let things = seeking.iter().map(|object| described(grid, *object)).collect();
    ObjectsSeen {
        lists,
        things,
        prims,
        settled,
    }
}

/// Why the lookup of the avatars nearby failed under this restriction.
fn nearby_hidden(rule: &str) -> String {
    format!("RLV hides the avatars nearby ({rule})")
}

/// Why the lookup of an avatar by a text that is no name failed.
const NO_AVATAR_NAME: &str = "the text is no avatar's name: a name is `First Last`, `first.last` or one word";

/// Why the lookup of a group by a text that is no group's name failed.
const NO_GROUP_NAME: &str = "the text is no group's name: a name has 1 to 35 bytes";

/// Why the lookup of an object by a text that is no object's name failed.
const NO_OBJECT_NAME: &str = "the text is no object's name: a name has 1 to 63 bytes";

/// Why the lookup of an object by a name failed that no object within
/// `metres` has.
fn no_object_named(name: &events::ObjectName, metres: f32) -> String {
    format!("no object within {metres} m is named `{name}`")
}

/// Why the lookup of an object by a UUID failed that the simulator has
/// not described within `metres`.
fn no_such_object(object: Uuid, metres: f32) -> String {
    format!("the simulator has described no object {object} within {metres} m")
}

/// How long a search for groups whose answers list no group of its name
/// goes on after the last of them: the grid marks no last message.
pub const GROUP_SEARCH_SETTLE: Duration = Duration::from_secs(1);

/// The high bits of the queries of the bot's searches for groups.
const GROUP_QUERY_BASE: u128 = 0x6772_6f75_7073 << 80;

/// A search for groups that a lookup of a group's name waits for: its
/// query, the name, and when its last answer came, if one has.
#[derive(Debug, Clone, Copy)]
struct GroupSearch {
    query: Uuid,
    name: events::GroupName,
    last: Option<Instant>,
}

/// Why the lookup of a group by a name the grid's search did not find
/// failed.
fn no_group_named(name: &events::GroupName) -> String {
    format!("the grid knows no group named `{name}`")
}

/// Why the lookup of a group by a name that more than one group has
/// failed.
fn groups_named(count: usize, name: &events::GroupName) -> String {
    format!("{count} groups are named `{name}`")
}

/// Why the lookup of an avatar by a name the grid's search did not find
/// failed.
fn nobody_named(name: &events::AvatarName) -> String {
    format!("the grid knows nobody named `{name}`")
}

/// The bot as a handler sees it.
impl handler::View for Bot {
    fn state(&self) -> Option<&events::AvatarState> {
        self.sight.as_ref()
    }

    fn step(&self, step: &handler::Step, standing: Standing) -> handler::Verdict {
        let overridden = self.rlv.overridden();
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = &self.grid {
            // The stand-in keeps restrictions of its own. Where the bot
            // keeps some, they are the ones in force, as on a session.
            let kept = self.rlv.in_force().filter(|kept| kept.count() > 0).or(grid.restrictions());
            let around = Surroundings {
                region: grid.region(),
                position: grid.position(),
                sitting: grid.sitting(),
            };
            return own_verdict(kept, &around, &|object| grid.thing(object), step, standing, overridden);
        }
        // Without a session there is nothing a restriction could hold.
        let Some(session) = &self.session else {
            return handler::Verdict::Go;
        };
        let around = Surroundings {
            region: session.region().map(str::to_string),
            position: session.position(),
            sitting: sitting(session),
        };
        own_verdict(
            self.rlv.in_force(),
            &around,
            &|object| session.thing(object),
            step,
            standing,
            overridden,
        )
    }

    fn region_of(&self, object: Uuid) -> Option<String> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(world) = &self.world {
            return world.region_of(object);
        }
        let session = self.session.as_ref().filter(|session| session.present().is_ok())?;
        session.region_of(object)
    }

    fn follows(&self) -> bool {
        self.rlv.follows()
    }

    fn friend(&self, avatar: Uuid) -> Option<bool> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = &self.grid {
            return (!grid.offline).then(|| grid.friends.is_friend(avatar));
        }
        let session = self.session.as_ref()?;
        Some(session.friends().is_friend(avatar))
    }

    fn member(&self, group: Uuid) -> Option<bool> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = &self.grid {
            return self.commands.member(group).filter(|_| !grid.offline);
        }
        self.session.as_ref()?;
        self.commands.member(group)
    }

    fn nearby(&self, avatar: Uuid) -> Option<bool> {
        match self.nearby_avatars() {
            Nearby::Known(avatars) => Some(avatars.contains(&avatar)),
            Nearby::Unknown | Nearby::Hidden(_) => None,
        }
    }

    fn friend_count(&self) -> Option<usize> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = &self.grid {
            return (!grid.offline).then(|| grid.friends.len());
        }
        let session = self.session.as_ref()?;
        Some(session.friends().len())
    }

    fn group_count(&self) -> Option<usize> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(grid) = &self.grid {
            return self.commands.group_count().filter(|_| !grid.offline);
        }
        self.session.as_ref()?;
        self.commands.group_count()
    }

    fn nearby_count(&self) -> Option<usize> {
        match self.nearby_avatars() {
            Nearby::Known(avatars) => Some(avatars.len()),
            Nearby::Unknown | Nearby::Hidden(_) => None,
        }
    }

    fn friends(&self) -> Option<Vec<events::Avatar>> {
        self.friend_ids().map(|ids| self.avatars_named(ids))
    }

    fn groups(&self) -> Option<Vec<events::Group>> {
        #[cfg(any(test, feature = "testing"))]
        let offline = self.grid.as_ref().map(|grid| grid.offline);
        #[cfg(not(any(test, feature = "testing")))]
        let offline: Option<bool> = None;
        if offline.unwrap_or(self.session.is_none()) {
            return None;
        }
        let mut groups: Vec<events::Group> = self
            .commands
            .group_list()?
            .into_iter()
            .map(|(id, name)| events::Group::new(id, &name))
            .collect();
        groups.sort_by_key(|group| group.uuid);
        Some(groups)
    }

    fn nearby_avatars(&self) -> Option<Vec<events::Avatar>> {
        match Bot::nearby_avatars(self) {
            Nearby::Known(avatars) => Some(self.avatars_named(avatars)),
            Nearby::Unknown | Nearby::Hidden(_) => None,
        }
    }

    fn nearby_objects(&self, reach: events::Reach) -> Option<Vec<events::Object>> {
        self.objects_nearby(reach)
    }

    fn nearby_object_count(&self, reach: events::Reach) -> Option<usize> {
        self.objects_nearby(reach).map(|objects| objects.len())
    }

    fn near_object(&self, object: Uuid, reach: events::Reach) -> Option<bool> {
        self.objects_nearby(reach)
            .map(|objects| objects.iter().any(|near| near.uuid == Some(object)))
    }

    fn object_named(&self, name: events::ObjectName, reach: events::Reach) -> Option<events::Object> {
        if name.is_none() {
            return None;
        }
        let metres = self.reach_seen(reach)?;
        let objects = self.around(|around| self.list_objects(around, metres))?;
        objects.into_iter().find(|object| name.is(&object.name))
    }

    fn object_of(&self, id: Uuid, reach: events::Reach) -> Option<events::Object> {
        let metres = self.reach_seen(reach)?;
        self.around(|around| self.prim_seen(around, id, metres))?
    }

    fn waits(&self, request: u64) -> bool {
        self.commands.request_waits(request)
    }

    fn dialog_waits(&self, dialog: u64) -> bool {
        self.commands.dialog_waits(dialog)
    }

    fn me(&self) -> Option<events::Avatar> {
        let uuid = self.own_id()?;
        // The name the bot logs in with; the display name where the bot
        // has looked its own avatar up.
        let name = format!("{} {}", self.config.first_name, self.config.last_name);
        let known = self.recorder.known(uuid, Instant::now()).or_else(|| self.commands.names_of(uuid));
        Some(events::Avatar {
            uuid,
            name: Some(name),
            display_name: known.map(|names| names.display).filter(|display| !display.is_empty()),
        })
    }

    fn looked_up(&self, lookup: &events::Lookup) -> Option<events::Outcome> {
        self.wanted.outcome(lookup)
    }

    fn avatar_named(&self, name: &str) -> Option<events::Avatar> {
        self.named_avatar(name, Instant::now())
    }

    fn avatar_of(&self, id: Uuid) -> Option<events::Avatar> {
        self.avatar_with_names(id, Instant::now())
    }

    fn group_named(&self, name: &str) -> Option<events::Group> {
        self.named_group(events::GroupName::of(name)).ok().flatten()
    }

    fn group_of(&self, id: Uuid) -> Option<events::Group> {
        self.group_with_name(id)
    }

    fn teleporting(&self) -> bool {
        self.commands.teleporting()
    }

    fn attachments_restored(&self) -> Option<&events::AttachmentsRestored> {
        self.outfit_event.as_ref()
    }
}

/// The bot as a module sees it.
impl View for Bot {
    fn region(&self) -> Option<&str> {
        self.session.as_ref().and_then(|session| session.region())
    }

    fn stopping(&self) -> bool {
        self.stopping
    }

    fn status(&self, via: Interface) -> String {
        Bot::status(self, via)
    }

    fn dialogs_waiting(&self) -> Vec<dialogs::Dialog> {
        self.commands.dialogs_waiting()
    }
}

/// Where a login asks to be placed while no location is held.
fn config_start(config: &Config) -> login::Start {
    match config.place {
        Place::Home => login::Start::Home,
        Place::Region { .. } | Place::Latest => login::Start::Last,
    }
}

/// Whether the avatar is seated on the object `sit` names: the simulator
/// named that object, or answered the bot's request for it.
fn on_target(sit: SitState, seat: Seat) -> bool {
    matches!((sit, seat), (SitState::Object(target), Seat::Object(sat)) if sat.is_on(target))
}

/// Where the avatar is, for `status`.
struct Whereabouts<'a> {
    region: &'a str,
    position: Option<Vector3>,
    seat: Seat,
    /// What the object the avatar sits on is called, once the simulator
    /// has said.
    seat_name: Option<&'a str>,
}

/// The text of the `status` answer. `here` is missing while the avatar is
/// not in a region.
fn status_text(here: Option<Whereabouts>, held: &Placement, manual: bool) -> String {
    let mut lines = Vec::new();
    lines.push(format!("connected: {}", if here.is_some() { "yes" } else { "no" }));
    if let Some(Whereabouts {
        region,
        position,
        seat,
        seat_name,
    }) = here
    {
        lines.push(format!("region: {region}"));
        if let Some(position) = position {
            let [x, y, z] = position.map(persist::coordinate);
            lines.push(format!("position: {x}, {y}, {z}"));
        }
        let on_object = matches!(seat, Seat::Object(_) | Seat::Other);
        let seat = match seat {
            Seat::Unknown => "unknown".to_string(),
            Seat::None => "none".to_string(),
            Seat::Object(_) if on_target(held.sit, seat) => "target".to_string(),
            Seat::Object(sat) => format!("object {}", sat.prim),
            Seat::Other => "other".to_string(),
        };
        lines.push(format!("seat: {seat}"));
        if let Some(name) = seat_name.filter(|_| on_object) {
            lines.push(format!("seat name: {}", escape::escape(name)));
        }
    }
    lines.push(format!("persist: {held}"));
    lines.push(format!("mode: {}", if manual { "manual" } else { "holding" }));
    lines.join("\n")
}

/// The answer to `status`: `connected`, then the avatar's name, then the
/// rest of `place`, and the money lines when given: the balance as far as
/// known, the `limit` line's value, and whether RLV holds back the
/// descriptions of payments.
fn status_answer(avatar: &str, place: &str, money: Option<(Option<i64>, String, bool)>) -> String {
    let (connected, rest) = place.split_once('\n').unwrap_or((place, ""));
    let mut lines = vec![connected.to_string(), format!("avatar: {avatar}")];
    lines.extend(rest.lines().map(String::from));
    if let Some((balance, limit, blocked)) = money {
        let balance = balance.map_or("unknown".to_string(), |balance| format!("L${balance}"));
        lines.push(format!("balance: {balance}"));
        lines.push(format!("limit: {limit}"));
        if blocked {
            lines.push("pay description: blocked by RLV".to_string());
        }
    }
    lines.join("\n")
}

/// The payee of a `pay` as the log names it before it is resolved.
fn payee_words(payee: &PayTo) -> String {
    match payee {
        PayTo::Avatar(given) => format!("\"{given}\""),
        PayTo::Object(object) => format!("the object {object}"),
    }
}

/// Seconds since the Unix epoch.
pub fn wall_clock() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Opens the log files and reads the transactions file back. An error
/// names the key the config gave the file under.
pub fn open_logs(config: &Config) -> Result<(Logs, txlog::ReadBack), String> {
    let back = match &config.logs.transactions {
        Some(log) => txlog::read(&log.path).map_err(|e| format!("`{}`: {e}", log.key))?,
        None => txlog::ReadBack::default(),
    };
    let logs = Logs::open(&config.logs).map_err(|e| format!("`{}`: {}", e.key, e.message))?;
    if back.skipped > 0 {
        if let Some(log) = &config.logs.transactions {
            info!("{}: skipped {} row(s) that could not be read", log.path.display(), back.skipped);
        }
    }
    Ok((logs, back))
}

/// The limit as the transactions file leaves it at `now`, and the lines
/// the bot writes about payments when it starts.
fn payments_start(config: &Config, back: &txlog::ReadBack, now: u64) -> (Ledger, Vec<String>) {
    let Some(payments) = &config.payments else {
        return (Ledger::new(None, None), Vec::new());
    };
    let mut ledger = Ledger::from_config(payments);
    ledger.replay(back.counted(), now);
    let interfaces: Vec<String> = payments.interfaces().iter().map(|i| format!("`{i}`")).collect();
    let who = match interfaces.len() {
        0 => "no interface may pay".to_string(),
        1 => format!("{} may pay", interfaces[0]),
        n => format!("{} and {} may pay", interfaces[..n - 1].join(", "), interfaces[n - 1]),
    };
    let limit = match (payments.limit, payments.renew) {
        (None, _) => "no limit".to_string(),
        (Some(limit), Some(renew)) => format!(
            "a limit of L${limit} every {}, {} left",
            autoreply::format_duration(renew),
            payments::limit_text(&ledger, now)
        ),
        (Some(limit), None) => format!("a limit of L${limit}, {} left", payments::limit_text(&ledger, now)),
    };
    let mut lines = vec![format!("payments: {who}, with {limit}")];
    if payments.may(Interface::Handler) && payments.limit.is_none() {
        lines.push(
            "warning: `handler` may pay and `payments.limit` is \"unlimited\": nothing bounds what the handlers pay; \
             set a limit"
                .to_string(),
        );
    }
    (ledger, lines)
}

/// Runs the bot until it is done: starts its modules, logs in and keeps
/// the avatar in place, and on the way out writes what still waits and
/// stops the modules. Gives the status the program exits with.
pub fn run(bot: &mut Bot, incoming: &Receiver<Event>) -> i32 {
    bot.start_modules();
    let code = run_loop(bot, incoming);
    bot.flush_messages();
    bot.stop_modules();
    code
}

fn run_loop(bot: &mut Bot, incoming: &Receiver<Event>) -> i32 {
    loop {
        if let Flow::Exit(code) = bot.service_session() {
            return code;
        }
        bot.commands.tick(Instant::now());
        bot.decide_requests(Instant::now());
        bot.scan_objects(Instant::now());
        bot.restore_attachments(Instant::now());
        bot.pay_due(Instant::now());
        bot.service_messages();
        bot.pass_changes();
        bot.turn_modules();
        let mut wake = Instant::now() + IDLE_WAIT;
        if !bot.stopping {
            // The handlers are asked for their next step in every pass,
            // before the login is decided.
            match bot.reconcile() {
                Ok(Some(until)) => wake = wake.min(until),
                Ok(None) => {}
                Err(code) => return code,
            }
            match bot.startup_rest() {
                // A command of the script may have changed it as well.
                Ok(true) => continue,
                Ok(false) => {}
                Err(code) => return code,
            }
            // The answers the commands of the handlers got since, and
            // what the handlers make of what the script did.
            if bot.service_handlers(Instant::now()) {
                continue;
            }
        }
        if let Some(deadline) = bot.next_deadline() {
            wake = wake.min(deadline);
        }
        match incoming.recv_timeout(wake.saturating_duration_since(Instant::now())) {
            Ok(event) => {
                if let Flow::Exit(code) = bot.handle(event) {
                    return code;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            // Cannot happen while `bot` holds a sender.
            Err(RecvTimeoutError::Disconnected) => return EXIT_FATAL,
        }
    }
}

/// What the task of the startup script is lent: the bot, and the time.
struct ForBot;

impl rt::Family for ForBot {
    type Lent<'a> = ScriptLent<'a>;
}

struct ScriptLent<'a> {
    bot: &'a mut Bot,
    now: Instant,
}

/// The rest of the startup script: each command in turn, its line in the
/// log, the command handed to the bot and its answer awaited, or the
/// time of a `sleep` let pass; a refusal ends it.
async fn script_rest(cx: rt::Cx<ForBot>) {
    loop {
        let Some(line) = cx.with(|lent| lent.bot.next_script_line()).await else {
            return;
        };
        let number = line.number;
        let outcome = match line.request {
            Request::Sleep(length) => {
                cx.sleep(length).await;
                Ok(None)
            }
            request => {
                let (reply, answer) = mpsc::channel();
                let exit = cx
                    .with(move |lent| {
                        lent.bot.with_handlers(|handlers, _| handlers.in_script(true));
                        let flow = lent.bot.control(request, reply, lent.now);
                        lent.bot.with_handlers(|handlers, _| handlers.in_script(false));
                        match flow {
                            Flow::Exit(code) => {
                                lent.bot.script_exit = Some(code);
                                true
                            }
                            Flow::Continue => false,
                        }
                    })
                    .await;
                // The bot stops: its answer is taken at the next call.
                if exit {
                    cx.later().await;
                }
                rt::ready(|| match answer.try_recv() {
                    Ok(Response::Ok(text)) => Some(Ok(text)),
                    Ok(Response::Error(reason)) => Some(Err(reason)),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => Some(Err("the command got no answer".to_string())),
                })
                .await
            }
        };
        if !cx.with(move |lent| lent.bot.script_line_ended(number, outcome)).await {
            return;
        }
    }
}

/// What the tests of the bot, here and beside its modules, drive it
/// with: a bot that has not logged in, the control answers it gives, and
/// ways into what it otherwise keeps to itself.
/// Writes a line of the bot's own doing to the operator log, where the
/// tests can read it back (`commands::take_log`).
fn operator_line(line: &str) {
    info!("{line}");
    #[cfg(any(test, feature = "testing"))]
    commands::logged(line);
}

#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use super::*;
    use crate::commands::testing::FakeGrid;
    use crate::config::testing::rlv_on;

    /// A bot that has not logged in and has no handlers, and the control
    /// answers it gives.
    pub fn bot(config: Config) -> Bot {
        bot_with(config, Vec::new())
    }

    /// The same with these handlers.
    pub fn bot_with(config: Config, handlers: Vec<Box<dyn Handler>>) -> Bot {
        let (events, _incoming) = mpsc::channel();
        Bot::new(config, Logs::none(), events, Vec::new(), handlers)
    }

    pub fn command(bot: &mut Bot, line: &str) -> Response {
        let (reply, answer) = mpsc::channel();
        let request = Request::decode(line.as_bytes()).unwrap();
        assert!(matches!(bot.control(request, reply, Instant::now()), Flow::Continue));
        answer.try_recv().unwrap()
    }

    pub fn ok(bot: &mut Bot, line: &str) -> String {
        match command(bot, line) {
            Response::Ok(Some(text)) => text,
            other => panic!("{line}: expected an answer with a text, got {other:?}"),
        }
    }

    pub fn refused(bot: &mut Bot, line: &str) -> String {
        match command(bot, line) {
            Response::Error(reason) => reason,
            other => panic!("{line}: expected an error, got {other:?}"),
        }
    }

    /// The session tells the bot this, and the pass in which it does is
    /// over: the requests that began to wait with it have been handed to
    /// the handlers.
    pub fn hear(bot: &mut Bot, event: SessionEvent) {
        hear_at(bot, event, Instant::now());
    }

    /// The same at the moment `now`.
    pub fn hear_at(bot: &mut Bot, event: SessionEvent, now: Instant) {
        assert!(matches!(bot.apply(event, now), Flow::Continue));
        bot.take_arrivals(now);
    }

    /// What the main loop does at `now` about the requests that waited
    /// too long for the grid to say who is behind them, after the
    /// commands have looked at what they wait for.
    pub fn requests_due(bot: &mut Bot, now: Instant) {
        bot.commands.tick(now);
        bot.decide_requests(now);
    }

    /// What a pass of the main loop does at `now` about payments: what
    /// waited too long is given up, a handler's payment that waited for
    /// its turn starts, and the handlers go on with the answers.
    pub fn pay_due(bot: &mut Bot, now: Instant) {
        bot.pay_due(now);
        bot.take_transactions(now);
        bot.service_handlers(now);
    }

    /// The kinds of the transactions recorded since the last call, in
    /// the order they were recorded.
    pub fn transactions(bot: &mut Bot) -> Vec<txlog::Kind> {
        bot.take_transactions(Instant::now());
        bot.recorder
            .flush_all(Instant::now())
            .into_iter()
            .filter_map(|recorded| match recorded {
                Recorded::Transaction(transaction) => Some(transaction.kind),
                _ => None,
            })
            .collect()
    }

    /// When the main loop would wake the bot next, whatever comes.
    pub fn next_deadline(bot: &Bot) -> Option<Instant> {
        bot.next_deadline()
    }

    /// What the main loop does at `now` about the attachments it is to
    /// compare with the Current Outfit folder after a region entry.
    pub fn attachments_due(bot: &mut Bot, now: Instant) {
        bot.restore_attachments(now);
    }

    /// What a pass of the main loop does at `now` with what came in
    /// meanwhile and did not come through `hear`: the requests that
    /// began to wait are handed to the handlers, and the handlers go on.
    pub fn pass(bot: &mut Bot, now: Instant) {
        bot.take_arrivals(now);
        bot.service_handlers(now);
    }

    /// A name lookup came to nothing for these avatars.
    pub fn names_failed(bot: &mut Bot, ids: &[Uuid], now: Instant) {
        bot.names_failed(ids, now);
    }

    /// The avatars whose names the bot asked the grid for since the last
    /// look.
    pub fn name_lookups(bot: &mut Bot) -> Vec<Uuid> {
        bot.recorder.take_lookups()
    }

    /// The lookups the handlers asked the bot for that it still keeps:
    /// those under way and those answered in the last 5 seconds.
    pub fn handler_lookups(bot: &Bot) -> Vec<crate::events::Lookup> {
        bot.wanted.lookups()
    }

    /// The inventory worker answers the job with this id.
    pub fn inventory_answered(bot: &mut Bot, id: u64, result: Result<inventory::Outcome, inventory::Failed>) {
        let answer = NetEvent::Inventory { id, generation: 0, result };
        assert!(matches!(bot.handle(Event::Net(answer)), Flow::Continue));
    }

    /// The grid says what this experience is called, or that it cannot.
    pub fn experience_named(bot: &mut Bot, id: Uuid, name: Option<&str>) {
        let name = name.map(str::to_string);
        assert!(matches!(
            bot.handle(Event::Net(NetEvent::ExperienceNamed { id, name })),
            Flow::Continue
        ));
    }

    /// Hands the bot a command whose answer may come later.
    pub fn send(bot: &mut Bot, line: &str) -> Receiver<Response> {
        let (reply, answer) = mpsc::channel();
        let request = Request::decode(line.as_bytes()).unwrap();
        assert!(matches!(bot.control(request, reply, Instant::now()), Flow::Continue));
        answer
    }

    /// What the simulator was asked for since the last look.
    pub fn asked(bot: &mut Bot) -> Vec<commands::testing::Call> {
        std::mem::take(&mut bot.grid_mut().calls)
    }

    /// The instant messages recorded since the last call: kind and text.
    pub fn recorded(bot: &mut Bot) -> Vec<(String, String)> {
        let records = bot.recorder.flush_all(Instant::now());
        records
            .into_iter()
            .map(|record| record.message().clone())
            .map(|record| (record.kind, record.text))
            .collect()
    }

    /// The group messages recorded since the last call: kind and text.
    pub fn group_records(bot: &mut Bot) -> Vec<(String, String)> {
        bot.take_transactions(Instant::now());
        bot.recorder
            .flush_all(Instant::now())
            .into_iter()
            .filter_map(|recorded| match recorded {
                Recorded::Group(message) => Some((message.kind.name().to_string(), message.text)),
                _ => None,
            })
            .collect()
    }

    /// Whether the startup script has nothing left to run.
    pub fn script_is_over(bot: &Bot) -> bool {
        !bot.script.waiting() && !bot.script.running()
    }

    /// Whether the rest of the startup script still waits for the avatar
    /// to be in place.
    pub fn script_waits(bot: &Bot) -> bool {
        bot.script.waiting()
    }

    /// Goes on with the rest of the startup script, as the main loop does
    /// in every pass. Returns whether anything happened.
    pub fn run_script(bot: &mut Bot) -> bool {
        bot.startup_rest().expect("a script that does not stop the bot")
    }

    /// Goes on with the handlers as the main loop does in every pass, at
    /// the moment `now`. Returns whether anything was done.
    pub fn serve(bot: &mut Bot, now: Instant) -> bool {
        bot.service_handlers(now)
    }

    /// What the bot does about logging in at `now`, after the handlers
    /// have had their say: where it asks to be placed, or how long it
    /// waits.
    pub fn login_decision(bot: &mut Bot, now: Instant) -> Decision {
        bot.decide(now)
    }

    /// What the bot does once the commands have dealt with something of
    /// the session's that did not come through `hear`: the movements they
    /// began are events for the handlers.
    pub fn moved(bot: &mut Bot) {
        let now = Instant::now();
        bot.take_moves(now);
        bot.service_handlers(now);
    }

    /// The avatar's surroundings as a session would tell them, for a bot
    /// that has none.
    #[derive(Clone)]
    pub struct Around {
        pub here: Location,
        pub sitting: persist::Sitting,
        /// The position the simulator last reported.
        pub reported: Option<Vector3>,
        /// The simulator has said where the seat is.
        pub placed: bool,
        pub seat_name: &'static str,
        /// An object the simulator has described in this region.
        pub learned: Option<Uuid>,
    }

    impl Around {
        /// Standing at this place, where the simulator reported it.
        pub fn standing(region: &str, position: Vector3) -> Around {
            Around {
                here: Location {
                    region: region.to_string(),
                    position,
                },
                sitting: persist::Sitting::Standing,
                reported: Some(position),
                placed: false,
                seat_name: "",
                learned: None,
            }
        }

        /// Seated on `prim`, which puts the avatar at `position` once the
        /// simulator has said where it is; until then `position` is where
        /// the avatar was before the sit.
        pub fn seated(region: &str, prim: Uuid, position: Vector3, placed: bool) -> Around {
            Around {
                sitting: persist::Sitting::Object(prim),
                reported: Some([0.0, 0.5, 0.6]),
                placed,
                ..Around::standing(region, position)
            }
        }
    }

    impl World for Around {
        fn here(&self) -> Location {
            self.here.clone()
        }
        fn sitting(&self) -> persist::Sitting {
            self.sitting
        }
        fn region_of(&self, object: Uuid) -> Option<String> {
            (self.learned == Some(object)).then(|| self.here.region.clone())
        }
        fn reported(&self) -> Option<Vector3> {
            self.reported
        }
        fn seat_placed(&self) -> bool {
            self.placed
        }
        fn seat_name(&self) -> String {
            self.seat_name.to_string()
        }
    }

    /// The bot has taken in what the simulators sent, which left the
    /// avatar's surroundings as `around`: none without a session.
    pub fn looks(bot: &mut Bot, around: Option<Around>) {
        bot.world = around.map(|around| Box::new(around) as Box<dyn World>);
        assert!(matches!(bot.service_session(), Flow::Continue));
    }

    /// An object of the avatar's that sends RLV commands.
    pub fn collar() -> Issuer {
        Issuer {
            id: Uuid::from_bytes([7; 16]),
            name: "Collar".to_string(),
            operator: false,
        }
    }

    /// What an object says to its owner, dealt with as if the avatar
    /// could act: a bot under test has no session.
    pub fn says(bot: &mut Bot, issuer: &Issuer, text: &str) {
        bot.rlv_message(issuer, text, Instant::now());
    }

    /// A bot with RLV on and a grid where Jane stands 5 metres from the
    /// avatar and a sign of a group 3 metres away, the collar holding
    /// `held` there.
    pub fn among_others(held: &[&str]) -> Bot {
        let mut bot = bot(rlv_on());
        let sign = Uuid::from_bytes([0x51; 16]);
        let mut grid = commands::testing::FakeGrid {
            position: Some([100.0, 100.0, 25.0]),
            avatars: vec![avatars::Seen {
                id: Uuid::from_bytes([1; 16]),
                position: [105.0, 100.0],
                height: Some(25.0),
                hidden: false,
            }],
            friends: friends::Friends::new(&[(Uuid::from_bytes([1; 16]), friends::SEE_ONLINE)]),
            ..commands::testing::FakeGrid::default()
        };
        grid.sightings = vec![scan::Sighting {
            object: sign,
            local_id: 700,
            distance: 3.0,
            position: [0.0; 3],
            flags: 0,
            attachment: false,
            child: false,
            parent: None,
            properties: Some(udp::messages::Properties {
                object: sign,
                owner: Uuid::from_bytes([1; 16]),
                group: Uuid::nil(),
                name: "Sign".to_string(),
                description: String::new(),
            }),
        }];
        let collar = rlv::Who::Object(Uuid::from_bytes([0xC0; 16]));
        for text in held {
            let (behaviour, option) = match text.split_once(':') {
                Some((behaviour, option)) => (behaviour, Some(option)),
                None => (*text, None),
            };
            grid.kept.set(collar, "Collar", behaviour, option);
        }
        bot.grid = Some(grid);
        bot
    }

    impl Bot {
        /// Puts the bot on a simulator that is a stand-in.
        pub fn set_grid(&mut self, grid: FakeGrid) {
            self.grid = Some(grid);
        }

        /// The stand-in for the simulator, which the bot was given.
        pub fn grid_mut(&mut self) -> &mut FakeGrid {
            self.grid.as_mut().expect("a bot on a stand-in for the simulator")
        }

        pub fn take_grid(&mut self) -> Option<FakeGrid> {
            self.grid.take()
        }

        pub fn commands_mut(&mut self) -> &mut Commands {
            &mut self.commands
        }

        pub fn set_rlv(&mut self, rlv: Rlv) {
            self.rlv = rlv;
        }

        pub fn is_stopping(&self) -> bool {
            self.stopping
        }

        /// The placement mode as the bot has been told it: the avatar
        /// stays where commands put it.
        pub fn is_manual(&self) -> bool {
            self.manual
        }

        /// The held placement as the bot has been told it.
        pub fn held(&self) -> &Placement {
            &self.placement
        }

        /// The lines the event handlers wrote to the operator log since
        /// this was last asked.
        pub fn take_handler_lines(&mut self) -> Vec<String> {
            std::mem::take(&mut self.handler_lines)
        }

        /// The avatar the bot logs in.
        pub fn agent(&self) -> Uuid {
            self.inventory.agent
        }

        /// The way to the bot's main loop.
        pub fn events(&self) -> Sender<Event> {
            self.events.clone()
        }

        pub fn add_module(&mut self, module: Box<dyn Module>) {
            self.modules.push(module);
        }

        /// How many modules the bot has.
        pub fn module_count(&self) -> usize {
            self.modules.len()
        }

        /// The module of this type, which a test put into the bot.
        pub fn module<T: 'static>(&mut self) -> &mut T {
            let found = self.modules.iter_mut().find_map(|module| module.as_any().downcast_mut::<T>());
            found.expect("a module of this type")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::config::Sit;
    use crate::rlv::Who;
    use crate::{config, msglog, perms};
    use std::path::Path;

    // ------------------------------------------------------- placement

    use config::testing::{bare, full, rlv_on, script, transactions_at, unlimited, OBJECT};

    fn object() -> Uuid {
        Uuid::parse_str(OBJECT).unwrap()
    }

    fn at(region: &str, x: f32, y: f32, z: f32) -> Location {
        Location {
            region: region.to_string(),
            position: [x, y, z],
        }
    }

    fn sat(prim: Uuid, requested: Option<Uuid>) -> Seat {
        Seat::Object(session::Sat { prim, requested })
    }

    #[test]
    fn the_config_describes_the_placement_to_start_with() {
        let placement = Placement::of_config(&full());
        assert_eq!(
            placement,
            Placement {
                location: Some(at("Target", 128.0, 128.0, 25.0)),
                sit: SitState::Object(object())
            }
        );
        let ground = Config {
            sit: Some(Sit::Ground),
            place: Place::Home,
            ..bare()
        };
        assert_eq!(
            Placement::of_config(&ground),
            Placement {
                location: None,
                sit: SitState::Ground
            }
        );
        assert_eq!(config_start(&ground), login::Start::Home);
        let bare = bare();
        assert_eq!(
            Placement::of_config(&bare),
            Placement {
                location: None,
                sit: SitState::Stand
            }
        );
        assert_eq!(config_start(&bare), login::Start::Last);
    }

    #[test]
    fn the_target_is_the_object_asked_for_or_the_prim_named() {
        let (child, root, other) = (object(), Uuid::from_u128(2), Uuid::from_u128(3));
        // The config names a child prim; the simulator seats the avatar on the root.
        assert!(on_target(SitState::Object(child), sat(root, Some(child))));
        // `cur` has made the root the held sit state.
        assert!(on_target(SitState::Object(root), sat(root, Some(child))));
        assert!(on_target(SitState::Object(root), sat(root, None)));
        // A sit nobody asked for counts only by the prim named.
        assert!(!on_target(SitState::Object(child), sat(root, None)));
        assert!(!on_target(SitState::Object(other), sat(root, Some(child))));
        for sit in [SitState::Ground, SitState::Stand, SitState::Unchanged] {
            assert!(!on_target(sit, sat(root, Some(child))));
        }
        assert!(!on_target(SitState::Object(child), Seat::None));
        assert!(!on_target(SitState::Object(child), Seat::Other));
    }

    #[test]
    fn status_shows_the_place_the_seat_and_the_held_placement() {
        let held = Placement {
            location: Some(at("Target", 128.0, 128.5, 25.0)),
            sit: SitState::Object(object()),
        };
        let here = Whereabouts {
            region: "Target",
            position: Some([131.004, 64.5, 23.0]),
            seat: sat(object(), None),
            seat_name: None,
        };
        assert_eq!(
            status_text(Some(here), &held, false),
            format!(
                "connected: yes\nregion: Target\nposition: 131, 64.5, 23\nseat: target\n\
                 persist: Target/128/128.5/25 {OBJECT}\nmode: holding"
            )
        );
        // On another object, in manual mode: the prim the simulator named.
        let other = Uuid::from_u128(7);
        let here = Whereabouts {
            region: "Home",
            position: None,
            seat: sat(other, Some(Uuid::from_u128(8))),
            seat_name: None,
        };
        assert_eq!(
            status_text(Some(here), &held, true),
            format!("connected: yes\nregion: Home\nseat: object {other}\npersist: Target/128/128.5/25 {OBJECT}\nmode: manual")
        );
        for (seat, word) in [(Seat::None, "none"), (Seat::Unknown, "unknown"), (Seat::Other, "other")] {
            let here = Whereabouts {
                region: "Home",
                position: None,
                seat,
                seat_name: None,
            };
            assert!(status_text(Some(here), &held, false).contains(&format!("\nseat: {word}\n")));
        }
    }

    #[test]
    fn status_names_what_the_avatar_sits_on() {
        let held = Placement {
            location: Some(at("Target", 128.0, 128.5, 25.0)),
            sit: SitState::Object(object()),
        };
        let seated = |seat, seat_name| {
            let here = Whereabouts {
                region: "Target",
                position: None,
                seat,
                seat_name,
            };
            status_text(Some(here), &held, false)
        };
        // On the held object: the name follows the seat.
        assert_eq!(
            seated(sat(object(), None), Some("Park Bench")),
            format!(
                "connected: yes\nregion: Target\nseat: target\nseat name: Park Bench\npersist: Target/128/128.5/25 {OBJECT}\nmode: holding"
            )
        );
        // On a child prim of another object: the prim the simulator
        // named, and the name of the linkset's root.
        let cushion = Uuid::from_u128(7);
        let text = seated(sat(cushion, None), Some("Sofa"));
        assert!(text.contains(&format!("\nseat: object {cushion}\nseat name: Sofa\n")), "{text}");
        assert!(seated(Seat::Other, Some("Sofa")).contains("\nseat: other\nseat name: Sofa\n"));
        // Not told yet: answered without the line.
        assert!(!seated(sat(object(), None), None).contains("seat name"));
        // Standing, on the ground, or not known: no seat to name.
        for seat in [Seat::None, Seat::Unknown] {
            assert!(!seated(seat, Some("Sofa")).contains("seat name"));
        }
        // A name stays on its line.
        let text = seated(sat(object(), None), Some("Two\nlines\tand a \\"));
        assert!(text.contains("\nseat name: Two\\nlines\\tand a \\\\\npersist:"), "{text}");
    }

    #[test]
    fn status_between_logins_shows_what_is_held() {
        let held = Placement {
            location: Some(at("Target", 128.0, 128.0, 25.0)),
            sit: SitState::Ground,
        };
        assert_eq!(
            status_text(None, &held, true),
            "connected: no\npersist: Target/128/128/25 ground\nmode: manual"
        );
        // Before the first login of a config without a position.
        let held = Placement {
            location: None,
            sit: SitState::Stand,
        };
        assert_eq!(
            status_text(None, &held, false),
            "connected: no\npersist: unknown stand\nmode: holding"
        );
    }

    // ------------------------------------------------------------------ RLV

    /// What an object named `Collar` says to its owner.
    fn owner_say(text: &str) -> SessionEvent {
        SessionEvent::Chat(session::Message {
            kind: "owner".to_string(),
            source: session::Source::Object {
                id: Some(Uuid::from_bytes([7; 16])),
                name: "Collar".to_string(),
                owner: Uuid::from_bytes([1; 16]),
                group_owned: false,
            },
            sent_at: None,
            text: text.to_string(),
        })
    }

    #[test]
    fn rlv_starts_as_the_config_says() {
        let mut plain = bot(full());
        assert_eq!(
            ok(&mut plain, "rlv\tstatus"),
            "rlv: off\npersist: drop\npersist override: none\nrestrictions: none"
        );
        let mut on = bot(rlv_on());
        assert_eq!(
            ok(&mut on, "rlv\tstatus"),
            "rlv: on\npersist: drop\npersist override: none\nrestrictions: none"
        );
        let mut following = bot(Config {
            rlv_persist: RlvPersist::Follow,
            ..full()
        });
        assert_eq!(
            ok(&mut following, "rlv\tstatus"),
            "rlv: off\npersist: follow\npersist override: none\nrestrictions: none"
        );
        // That table holds nothing at the start, whatever RLV does later.
        assert!(!following.is_manual());
    }

    #[test]
    fn rlv_mode_and_persist_are_switched_by_command_in_any_state() {
        // Between logins, in holding mode.
        let mut bot = bot(full());
        let held = bot.held().clone();
        assert_eq!(ok(&mut bot, "rlv\tmode\ton"), "rlv: on");
        assert_eq!(ok(&mut bot, "rlv\tmode\ton"), "rlv: on");
        assert_eq!(
            ok(&mut bot, "rlv\tstatus"),
            "rlv: on\npersist: drop\npersist override: none\nrestrictions: none"
        );
        // The persist setting does not care whether RLV is on.
        assert_eq!(ok(&mut bot, "rlv\tmode\toff"), "rlv: off");
        assert_eq!(ok(&mut bot, "rlv\tpersist\tfollow"), "rlv persist: follow");
        assert_eq!(ok(&mut bot, "rlv\tpersist\tfollow"), "rlv persist: follow");
        assert_eq!(
            ok(&mut bot, "rlv\tstatus"),
            "rlv: off\npersist: follow\npersist override: none\nrestrictions: none"
        );
        assert_eq!(ok(&mut bot, "rlv\tmode\ton"), "rlv: on");
        assert_eq!(
            ok(&mut bot, "rlv\tstatus"),
            "rlv: on\npersist: follow\npersist override: none\nrestrictions: none"
        );
        assert_eq!(ok(&mut bot, "rlv\tpersist\tdrop"), "rlv persist: drop");
        // None of it touches the placement.
        assert!(!bot.is_manual());
        assert_eq!(bot.held(), &held);
    }

    #[test]
    fn rlv_cmd_is_refused_while_rlv_is_off() {
        let mut bot = bot(full());
        let reason = refused(&mut bot, "rlv\tcmd\t@unsit=force");
        assert!(reason.contains("RLV is off") && reason.contains("rlv mode on"), "{reason}");
        assert!(!bot.is_manual());
    }

    #[test]
    fn rlv_cmd_answers_a_line_for_each_command() {
        let mut bot = bot(rlv_on());
        // Between logins nothing can be said or done; each says so.
        assert_eq!(
            refused(&mut bot, "rlv\tcmd\t@versionnum=5"),
            format!("versionnum=5: {}", session::NOT_CONNECTED)
        );
        assert_eq!(
            refused(&mut bot, "rlv\tcmd\tunsit=force"),
            format!("unsit=force: {}", session::NOT_CONNECTED)
        );
        assert_eq!(
            refused(&mut bot, "rlv\tcmd\t@versionnum=5,notify:5=add,nonsense,"),
            format!(
                "versionnum=5: {}\nnotify:5=add: not supported\nnonsense: malformed: it has no `=`",
                session::NOT_CONNECTED
            )
        );
        let reason = refused(&mut bot, "rlv\tcmd\t@");
        assert!(reason.contains("no RLV command"), "{reason}");
        // Nothing was carried out, so nothing changed.
        assert!(!bot.is_manual());
        assert!(!bot.rlv.has_waiting());
    }

    fn bench() -> Uuid {
        Uuid::from_bytes([9; 16])
    }

    // ------------------------------------------------------- restrictions

    fn cage() -> Issuer {
        Issuer {
            id: Uuid::from_bytes([8; 16]),
            name: "Cage".to_string(),
            operator: false,
        }
    }

    fn restriction_lines(bot: &mut Bot) -> Vec<String> {
        ok(bot, "rlv\tstatus").lines().skip(3).map(str::to_string).collect()
    }

    #[test]
    fn override_is_a_mode_between_on_and_off() {
        let mut bot = bot(full());
        // Not to be had while RLV is off.
        let reason = refused(&mut bot, "rlv\tmode\toverride");
        assert!(reason.contains("RLV is off") && reason.contains("rlv mode on"), "{reason}");
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: off\n"));
        assert_eq!(ok(&mut bot, "rlv\tmode\ton"), "rlv: on");
        assert_eq!(ok(&mut bot, "rlv\tmode\toverride"), "rlv: override");
        assert_eq!(ok(&mut bot, "rlv\tmode\toverride"), "rlv: override");
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override\n"));
        assert!(bot.rlv.is_on());
        // It lasts across a session loss, and is taken back by `on`.
        hear(&mut bot, SessionEvent::Lost("kicked".to_string()));
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override\n"));
        assert_eq!(ok(&mut bot, "rlv\tmode\ton"), "rlv: on");
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on\n"));
        // From override straight to off.
        ok(&mut bot, "rlv\tmode\toverride");
        assert_eq!(ok(&mut bot, "rlv\tmode\toff"), "rlv: off");
        assert!(!bot.rlv.is_on());
    }

    #[test]
    fn override_is_used_up_by_the_next_command_but_four() {
        let mut bot = bot(rlv_on());
        let mode = |bot: &mut Bot| ok(bot, "rlv\tstatus").lines().next().unwrap().to_string();
        ok(&mut bot, "rlv\tmode\toverride");
        // These never use it up: `status`, `perms` and every `rlv` command.
        ok(&mut bot, "status");
        assert_eq!(command(&mut bot, "perms\twaiting"), Response::Ok(None));
        // Nor does one a handler this bot does not have would answer.
        refused(&mut bot, "perms\tstatus");
        ok(&mut bot, "rlv\tpersist\tdrop");
        ok(&mut bot, "rlv\tcmd\t@sendim=n");
        refused(&mut bot, "rlv\tcmd\t@unsit=force");
        assert_eq!(mode(&mut bot), "rlv: override");
        // A command that fails for a reason of its own uses it up.
        assert_eq!(refused(&mut bot, "stand"), session::NOT_CONNECTED);
        assert_eq!(mode(&mut bot), "rlv: on");
        // So does one that no restriction concerns.
        ok(&mut bot, "rlv\tmode\toverride");
        refused(&mut bot, "sendtp\tJane Doe");
        assert_eq!(mode(&mut bot), "rlv: on");
        // And one that is malformed inside.
        ok(&mut bot, "rlv\tmode\toverride");
        refused(&mut bot, "sit\tnowhere");
        assert_eq!(mode(&mut bot), "rlv: on");
    }

    #[test]
    fn a_scan_reads_only() {
        let mut bot = bot(rlv_on());
        let mut grid = commands::testing::FakeGrid::default();
        let sign = Uuid::from_bytes([0x51; 16]);
        grid.sightings = vec![scan::Sighting {
            object: sign,
            local_id: 700,
            distance: 3.0,
            position: [0.0; 3],
            flags: 0,
            attachment: false,
            child: false,
            parent: None,
            properties: Some(udp::messages::Properties {
                object: sign,
                owner: Uuid::nil(),
                group: Uuid::from_bytes([0x6C; 16]),
                name: "Sign".to_string(),
                description: String::new(),
            }),
        }];
        bot.grid = Some(grid);
        ok(&mut bot, "rlv\tmode\toverride");
        let held = bot.held().to_string();

        // The answer comes once the waiting scans are looked at.
        let (reply, answer) = mpsc::channel();
        let request = Request::decode(b"scan\t20\t-n\tsign").unwrap();
        assert!(matches!(bot.control(request, reply, Instant::now()), Flow::Continue));
        assert!(answer.try_recv().is_err());
        bot.scan_objects(Instant::now());
        let Ok(Response::Ok(Some(line))) = answer.try_recv() else {
            panic!("no listing");
        };
        assert!(
            line.starts_with(&format!("{sign}\t3.0\t-\t")) && line.ends_with("\t(group)\tSign\t"),
            "{line}"
        );

        // It was the command the override let through, as any other is.
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on\n"));
        assert!(refused(&mut bot, "scan\t-x").contains("`-x`"));
        // Nor did it move the avatar or change what the bot holds.
        assert!(!bot.is_manual());
        assert_eq!(bot.held().to_string(), held);
        assert!(ok(&mut bot, "status").ends_with("mode: holding"));
        let calls = &bot.grid.as_ref().unwrap().calls;
        assert_eq!(calls[..], [commands::testing::Call::Reach(Some(20.0))]);
    }

    /// Carries out `line` and answers it after the waits it has: the text,
    /// or why it failed.
    fn waited(bot: &mut Bot, line: &str) -> Result<Option<String>, String> {
        let (reply, answer) = mpsc::channel();
        let request = Request::decode(line.as_bytes()).unwrap();
        assert!(matches!(bot.control(request, reply, Instant::now()), Flow::Continue));
        if let Ok(response) = answer.try_recv() {
            return match response {
                Response::Ok(text) => Ok(text),
                Response::Error(reason) => Err(reason),
            };
        }
        // The profiles asked for come at once; names are never given.
        let calls = std::mem::take(&mut bot.grid.as_mut().unwrap().calls);
        for call in calls {
            if let commands::testing::Call::Profile(id) = call {
                let profile = profile::Profile {
                    id,
                    ..profile::testing::full()
                };
                bot.commands.profile_received(profile);
            }
        }
        let later = Instant::now() + commands::SCAN_LIMIT + Duration::from_secs(1);
        bot.scan_objects(later);
        match answer.try_recv() {
            Ok(Response::Ok(text)) => Ok(text),
            Ok(Response::Error(reason)) => Err(reason),
            Err(e) => panic!("{line}: no answer: {e:?}"),
        }
    }

    #[test]
    fn scan_avatars_reads_only() {
        let mut bot = among_others(&[]);
        bot.grid.as_mut().unwrap().sitting = Sitting::Object;
        let held = bot.held().to_string();
        let listed = waited(&mut bot, "scan\tavatars").unwrap().unwrap();
        assert!(
            listed.starts_with(&format!("{}\t5.0\t105,100,25\t", Uuid::from_bytes([1; 16]))),
            "{listed}"
        );
        assert!(!bot.is_manual());
        assert_eq!(bot.held().to_string(), held);
        assert!(ok(&mut bot, "status").ends_with("mode: holding"));
        // No sit, no teleport, no object scan: nothing asked of the grid.
        assert_eq!(bot.grid.as_ref().unwrap().calls, []);
    }

    #[test]
    fn a_scan_under_an_override_is_held_to_nothing_and_uses_it_up() {
        // Restrictions on scans.
        let mut bot = among_others(&["shownames", "camdrawmax:10"]);
        let grid = bot.grid.as_mut().unwrap();
        let far = scan::Sighting {
            distance: 20.0,
            ..grid.sightings[0].clone()
        };
        grid.sightings.push(far);
        ok(&mut bot, "rlv\tmode\toverride");
        let listed = waited(&mut bot, "scan").unwrap().unwrap();
        // The owner, and out to the object scan's distance.
        assert!(listed.contains(&format!("\t{}\t?\tSign\t", Uuid::from_bytes([1; 16]))), "{listed}");
        assert_eq!(listed.lines().count(), 2);
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on\n"));
        // The next one is held to them.
        let listed = waited(&mut bot, "scan").unwrap().unwrap();
        assert!(listed.contains("\t?\t?\tSign\t"), "{listed}");
        assert_eq!(listed.lines().count(), 1);
        // None on scans: used up all the same.
        let mut bot = among_others(&["sendchat"]);
        ok(&mut bot, "rlv\tmode\toverride");
        waited(&mut bot, "scan").unwrap();
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on\n"));
    }

    #[test]
    fn scan_avatars_under_an_override_lets_one_through() {
        let mut bot = among_others(&["shownearby", "shownames"]);
        ok(&mut bot, "rlv\tmode\toverride");
        let listed = waited(&mut bot, "scan\tavatars").unwrap().unwrap();
        assert!(listed.starts_with(&Uuid::from_bytes([1; 16]).to_string()), "{listed}");
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on\n"));
        // Only one.
        let reason = waited(&mut bot, "scan\tavatars").unwrap_err();
        assert!(reason.contains("shownearby") && reason.contains("rlv mode override"), "{reason}");
    }

    #[test]
    fn friends_and_profile_leave_an_override_alone() {
        let mut bot = among_others(&["shownames", "shownearby", "showminimap"]);
        ok(&mut bot, "rlv\tmode\toverride");
        let listed = waited(&mut bot, "friends").unwrap().unwrap();
        assert_eq!(listed, format!("{}\toffline\t?\t?", Uuid::from_bytes([1; 16])));
        let profile = waited(&mut bot, &format!("profile\t{}", Uuid::from_bytes([1; 16])))
            .unwrap()
            .unwrap();
        assert!(
            profile.starts_with(&format!("id: {}\nonline: yes\nfriend: yes\n", Uuid::from_bytes([1; 16]))),
            "{profile}"
        );
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override\n"));
        assert!(ok(&mut bot, "status").ends_with("mode: holding"));
        assert!(!bot.is_manual());
    }

    #[test]
    fn restrictions_on_scans_change_nothing_else() {
        let mut bot = bot(rlv_on());
        let status = ok(&mut bot, "status");
        ok(&mut bot, "rlv\tcmd\t@shownames=n,shownearby=n,showminimap=n");
        assert_eq!(ok(&mut bot, "status"), status);
        let jane = Uuid::from_bytes([2; 16]);
        let said = session::Message {
            kind: "say".to_string(),
            source: session::Source::Avatar {
                id: jane,
                name: "Jane Doe".to_string(),
            },
            sent_at: None,
            text: "hello".to_string(),
        };
        hear(&mut bot, SessionEvent::Chat(said));
        let records = bot.recorder.flush_all(Instant::now());
        assert_eq!(records.len(), 1);
        let record = records[0].message();
        assert_eq!((record.avatar_name.as_str(), record.avatar_uuid), ("Jane Doe", Some(jane)));
    }

    #[test]
    fn a_scan_between_logins_is_refused() {
        let mut bot = bot(full());
        assert_eq!(refused(&mut bot, "scan"), session::NOT_CONNECTED);
        assert_eq!(refused(&mut bot, "scan\t96\t-s"), session::NOT_CONNECTED);
    }

    #[test]
    fn rlv_status_lists_the_restrictions_in_every_mode() {
        let mut bot = bot(rlv_on());
        assert_eq!(restriction_lines(&mut bot), ["restrictions: none"]);
        says(&mut bot, &collar(), "@detach=n,showloc=n");
        assert_eq!(ok(&mut bot, "rlv\tcmd\t@tploc=n"), "tploc=n: ok");
        let id = collar().id;
        let lines = [
            "restrictions: 3".to_string(),
            format!("Collar <{id}>: detach"),
            format!("Collar <{id}>: showloc (no effect)"),
            "operator: tploc".to_string(),
        ];
        assert_eq!(restriction_lines(&mut bot), lines);
        ok(&mut bot, "rlv\tmode\toff");
        assert_eq!(restriction_lines(&mut bot), lines);
        // Off keeps them, and they are there when RLV is on again.
        ok(&mut bot, "rlv\tmode\ton");
        assert_eq!(restriction_lines(&mut bot), lines);
    }

    #[test]
    fn rlv_cmd_holds_its_restrictions_apart_from_every_object() {
        let mut bot = bot(rlv_on());
        says(&mut bot, &collar(), "@detach=n");
        assert_eq!(ok(&mut bot, "rlv\tcmd\t@sendim=n,tploc=add"), "sendim=n: ok\ntploc=add: ok");
        // Setting again and lifting what is not set are carried out too.
        assert_eq!(ok(&mut bot, "rlv\tcmd\tsendim=n,unsit=y"), "sendim=n: ok\nunsit=y: ok");
        // An object's clear leaves the operator's alone.
        says(&mut bot, &collar(), "@clear");
        assert_eq!(
            restriction_lines(&mut bot),
            ["restrictions: 2", "operator: sendim", "operator: tploc"]
        );
        // And the operator's clear an object's.
        says(&mut bot, &collar(), "@detach=n");
        assert_eq!(ok(&mut bot, "rlv\tcmd\t@clear=tp"), "clear=tp: ok");
        assert_eq!(ok(&mut bot, "rlv\tcmd\t@clear"), "clear: ok");
        assert_eq!(
            restriction_lines(&mut bot),
            ["restrictions: 1".to_string(), format!("Collar <{}>: detach", collar().id)]
        );
        // What the bot does not keep is said so, and fails the command.
        assert_eq!(
            refused(&mut bot, "rlv\tcmd\t@fly=n,notify:5=add,frobnicate=n"),
            "fly=n: ok\nnotify:5=add: not supported\nfrobnicate=n: not supported"
        );
        assert_eq!(restriction_lines(&mut bot).len(), 3);
    }

    #[test]
    fn rlv_reset_clears_everything_in_any_mode() {
        let mut bot = bot(rlv_on());
        says(&mut bot, &collar(), "@detach=n,sendim=n");
        ok(&mut bot, "rlv\tcmd\t@tploc=n");
        let held = bot.held().clone();
        assert_eq!(ok(&mut bot, "rlv\treset"), "rlv reset: 3 restrictions cleared");
        assert_eq!(restriction_lines(&mut bot), ["restrictions: none"]);
        assert_eq!(ok(&mut bot, "rlv\treset"), "rlv reset: 0 restrictions cleared");
        // Nothing else changed, and an object may set a restriction again.
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on\npersist: drop\n"));
        assert!(!bot.is_manual());
        assert_eq!(bot.held(), &held);
        says(&mut bot, &collar(), "@detach=n");
        assert_eq!(restriction_lines(&mut bot).len(), 2);
        // While RLV is off as well, and it stays off.
        ok(&mut bot, "rlv\tmode\toff");
        assert_eq!(ok(&mut bot, "rlv\treset"), "rlv reset: 1 restrictions cleared");
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: off\n"));
        ok(&mut bot, "rlv\tmode\ton");
        assert_eq!(restriction_lines(&mut bot), ["restrictions: none"]);
    }

    #[test]
    fn an_objects_restrictions_end_with_the_object() {
        let mut bot = bot(rlv_on());
        let operator = "operator: tploc".to_string();
        let set = |bot: &mut Bot| {
            ok(bot, "rlv\treset");
            says(bot, &collar(), "@sendim=n,unsit=n");
            says(bot, &cage(), "@sittp=n");
            ok(bot, "rlv\tcmd\t@tploc=n");
        };
        // The simulator says the collar is gone.
        set(&mut bot);
        hear(&mut bot, SessionEvent::ObjectGone(collar().id));
        assert_eq!(
            restriction_lines(&mut bot),
            [
                "restrictions: 2".to_string(),
                format!("Cage <{}>: sittp", cage().id),
                operator.clone()
            ]
        );
        // One that held nothing is nothing.
        hear(&mut bot, SessionEvent::ObjectGone(Uuid::from_bytes([9; 16])));
        assert_eq!(restriction_lines(&mut bot).len(), 3);
        // The avatar leaves the region wearing the collar: the cage stays behind.
        set(&mut bot);
        hear(&mut bot, SessionEvent::RegionLeft { worn: vec![collar().id] });
        let lines = restriction_lines(&mut bot);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(!lines.iter().any(|line| line.starts_with("Cage")), "{lines:?}");
        // The session is lost: the operator's are all that is left.
        set(&mut bot);
        hear(&mut bot, SessionEvent::Lost("kicked".to_string()));
        assert_eq!(restriction_lines(&mut bot), ["restrictions: 1".to_string(), operator.clone()]);
        // All of it while RLV is off, too.
        set(&mut bot);
        ok(&mut bot, "rlv\tmode\toff");
        hear(&mut bot, SessionEvent::ObjectGone(cage().id));
        hear(&mut bot, SessionEvent::RegionLeft { worn: vec![] });
        ok(&mut bot, "rlv\tmode\ton");
        assert_eq!(restriction_lines(&mut bot), ["restrictions: 1".to_string(), operator]);
    }

    #[test]
    fn the_persist_override_setting_starts_from_the_config_and_is_switched_by_command() {
        let line = |bot: &mut Bot| ok(bot, "rlv\tstatus").lines().nth(2).unwrap().to_string();
        let mut plain = bot(full());
        assert_eq!(line(&mut plain), "persist override: none");
        let mut both = bot(Config {
            persist_override: PersistOverride { sit: true, tp: true },
            ..full()
        });
        assert_eq!(line(&mut both), "persist override: sit, tp");
        // By command, in any mode, also when nothing changes.
        let held = plain.held().clone();
        assert_eq!(ok(&mut plain, "rlv\tpersist\toverride\ttp"), "rlv persist override: tp");
        assert_eq!(ok(&mut plain, "rlv\tpersist\toverride\ttp"), "rlv persist override: tp");
        assert_eq!(line(&mut plain), "persist override: tp");
        assert_eq!(ok(&mut plain, "rlv\tpersist\toverride\ttp\tsit"), "rlv persist override: sit, tp");
        assert_eq!(ok(&mut plain, "rlv\tpersist\toverride\tsit"), "rlv persist override: sit");
        assert_eq!(ok(&mut plain, "rlv\tpersist\toverride\tnone"), "rlv persist override: none");
        // The other settings, the mode and the placement stay.
        ok(&mut plain, "rlv\tpersist\tfollow");
        ok(&mut plain, "rlv\tpersist\toverride\ttp");
        assert_eq!(
            ok(&mut plain, "rlv\tstatus"),
            "rlv: off\npersist: follow\npersist override: tp\nrestrictions: none"
        );
        assert!(!plain.is_manual());
        assert_eq!(plain.held(), &held);
        // It lasts across a session loss.
        hear(&mut plain, SessionEvent::Lost("kicked".to_string()));
        assert_eq!(line(&mut plain), "persist override: tp");
    }

    #[test]
    fn owner_chat_is_read_as_rlv_only_while_rlv_is_on() {
        let now = Instant::now();
        // Off: the line is chat and nothing else.
        let mut off = bot(full());
        hear(&mut off, owner_say("@versionnum=5"));
        assert!(!off.rlv.has_waiting());
        assert_eq!(off.recorder.flush_all(now).len(), 1);
        // On: it is recorded all the same, and, with the avatar not in a
        // region yet, kept until it is.
        let mut on = bot(rlv_on());
        hear(&mut on, owner_say("@versionnum=5"));
        hear(&mut on, owner_say("@unsit=force"));
        assert!(on.rlv.has_waiting());
        assert_eq!(on.recorder.flush_all(now).len(), 2);
        // What waits goes with the session, and with RLV.
        on.drop_session();
        assert!(!on.rlv.has_waiting());
        hear(&mut on, owner_say("@versionnum=5"));
        assert_eq!(ok(&mut on, "rlv\tmode\toff"), "rlv: off");
        assert!(!on.rlv.has_waiting());
        // `rlv cmd` is answered, not kept.
        assert_eq!(ok(&mut on, "rlv\tmode\ton"), "rlv: on");
        refused(&mut on, "rlv\tcmd\t@versionnum=5");
        assert!(!on.rlv.has_waiting());
    }

    #[test]
    fn other_chat_is_never_read_as_rlv() {
        let mut bot = bot(rlv_on());
        let say = |kind: &str, source: session::Source, text: &str| {
            SessionEvent::Chat(session::Message {
                kind: kind.to_string(),
                source,
                sent_at: None,
                text: text.to_string(),
            })
        };
        let object = || session::Source::Object {
            id: Some(Uuid::from_bytes([7; 16])),
            name: "Collar".to_string(),
            owner: Uuid::from_bytes([1; 16]),
            group_owned: false,
        };
        let avatar = || session::Source::Avatar {
            id: Uuid::from_bytes([2; 16]),
            name: "Jane Doe".to_string(),
        };
        hear(&mut bot, say("say", object(), "@unsit=force"));
        hear(&mut bot, say("owner", object(), "Battery low"));
        hear(&mut bot, say("say", avatar(), "@unsit=force"));
        hear(&mut bot, say("owner", avatar(), "@unsit=force"));
        let message = session::Message {
            kind: "im".to_string(),
            source: avatar(),
            sent_at: None,
            text: "@version".to_string(),
        };
        hear(&mut bot, SessionEvent::InstantMessage(message));
        assert!(!bot.rlv.has_waiting());
        // All of it is recorded as what it is.
        assert_eq!(bot.recorder.flush_all(Instant::now()).len(), 5);
    }
    // ------------------------------------------------- startup script

    /// A bot with `script` as its startup script and `more` after it in
    /// the config, the head of the script carried out.
    fn scripted(config: Config, text: &str) -> Bot {
        let mut bot = bot(Config {
            startup: script(text),
            ..config
        });
        bot.startup_head(Instant::now()).unwrap();
        bot
    }

    /// The same on a simulator that takes everything, with a recording
    /// handler where `rslbot` has the handler that holds the placement:
    /// it answers `persist` and `home`, is handed the movements, and
    /// raises what the test tells it to.
    fn scripted_with(config: Config, text: &str) -> (Bot, Recording) {
        let (handler, got) = recording("keeper", &["moved:tp", "moved:sit", "moved:stand"]);
        got.own("persist", Ok("held"));
        got.own("home", Ok("held"));
        let config = Config {
            startup: script(text),
            ..config
        };
        let mut bot = bot_with(config, vec![handler]);
        bot.startup_head(Instant::now()).unwrap();
        bot.grid = Some(commands::testing::FakeGrid::default());
        (bot, got)
    }

    /// The handler raises `placed`: the avatar was found in place.
    fn raise_placed(bot: &mut Bot, got: &Recording) {
        got.raise(events::Event::Placed { time: 0 });
        assert!(bot.service_handlers(Instant::now()));
    }

    /// A bot as `scripted_with` makes it, whose avatar was found in place.
    fn in_place(config: Config, text: &str) -> (Bot, Recording) {
        let (mut bot, got) = scripted_with(config, text);
        raise_placed(&mut bot, &got);
        (bot, got)
    }

    /// The avatar of a bot without handlers was found in place, as far
    /// as the bot is told.
    fn found_in_place(bot: &mut Bot) {
        bot.fire(&events::Event::Placed { time: 0 }, Instant::now());
    }

    fn said(text: &str) -> commands::testing::Call {
        commands::testing::Call::Say(0, 1, text.to_string())
    }

    #[test]
    fn the_head_comes_after_the_deprecated_keys() {
        let mut bot = scripted(rlv_on(), "rlv mode off\n");
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: off"));
        let config = Config {
            persist_override: PersistOverride { sit: true, tp: true },
            ..rlv_on()
        };
        let mut bot = scripted(config, "rlv persist override sit\n");
        assert!(ok(&mut bot, "rlv\tstatus").contains("\npersist override: sit\n"));
    }

    #[test]
    fn the_head_ends_at_the_first_command_that_is_no_setting() {
        let mut bot = scripted(full(), "rlv mode on\nsay hello\nrlv persist follow\n");
        let status = ok(&mut bot, "rlv\tstatus");
        assert!(status.starts_with("rlv: on\npersist: drop"), "{status}");
        assert!(bot.script.waiting());
        // A script that starts with another command has no head.
        let mut bot = scripted(full(), "say hello\nrlv mode on\n");
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: off"));
        assert!(bot.script.waiting());
    }

    #[test]
    fn a_setting_command_refused_at_the_head_is_reported_with_its_line() {
        let head = |script: &str| {
            let mut bot = bot(Config {
                startup: config::testing::script(script),
                ..full()
            });
            bot.startup_head(Instant::now()).unwrap_err()
        };
        // The rules are a handler's, which this bot does not have.
        let error = head("rlv mode on\nperms autoaccept money all\nsay hello\n");
        assert_eq!(error.line, 2);
        assert!(error.reason.contains("`perms`"), "{}", error.reason);
        let error = head("# one\n\nrlv mode override\n");
        assert_eq!(error.line, 3);
        assert!(error.reason.contains("off"), "{}", error.reason);
        // A command of a handler the bot does not have is refused too.
        let error = head("autoreply pause 2h\n");
        assert!(error.reason.contains("`autoreply`"), "{}", error.reason);
    }

    #[test]
    fn the_rest_starts_when_the_config_placement_is_reached() {
        let (mut bot, got) = scripted_with(full(), "rlv mode on\nsay hello\n");
        // Not before: the avatar is not in place.
        assert_eq!(bot.startup_rest(), Ok(false));
        assert!(asked(&mut bot).is_empty());
        assert!(bot.script.waiting());
        // What is held, and in which mode, does not start it.
        got.raise(events::Event::Placement(events::PlacementChange {
            time: 0,
            mode: events::PlacementMode::Holding,
            location: None,
            sit: SitState::Ground,
        }));
        assert!(bot.service_handlers(Instant::now()));
        assert!(bot.script.waiting());
        assert_eq!(bot.startup_rest(), Ok(false));
        // The first `placed` lets the rest run.
        raise_placed(&mut bot, &got);
        assert!(bot.script.running());
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(asked(&mut bot), [said("hello")]);
        assert!(script_is_over(&bot));
        assert_eq!(bot.startup_rest(), Ok(false));
        // A later one starts nothing again.
        raise_placed(&mut bot, &got);
        assert!(script_is_over(&bot));
        assert_eq!(bot.startup_rest(), Ok(false));
        assert!(asked(&mut bot).is_empty());
    }

    #[test]
    fn the_rest_runs_one_command_at_a_time() {
        let seat = Uuid::from_bytes([9; 16]);
        let (mut bot, got) = in_place(full(), &format!("tp 128 128 25 Home\nsit {seat}\nsay hello\n"));
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(
            asked(&mut bot),
            [commands::testing::Call::Teleport("Home".to_string(), [128.0, 128.0, 25.0])]
        );
        // The sit waits for the teleport's answer.
        assert_eq!(bot.startup_rest(), Ok(false));
        assert!(asked(&mut bot).is_empty());
        bot.commands.arrived("Home");
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(asked(&mut bot), [commands::testing::Call::Sit(seat)]);
        assert_eq!(bot.startup_rest(), Ok(false));
        bot.commands.seated(seat);
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(asked(&mut bot), [said("hello")]);
        assert!(script_is_over(&bot));
        // The script's commands are the operator's: they moved the avatar.
        let by: Vec<events::SentBy> = moves(&got).iter().map(|moved| moved.by).collect();
        assert_eq!(by, [events::SentBy::Operator, events::SentBy::Operator]);
    }

    #[test]
    fn a_refused_command_stops_the_script_and_not_the_bot() {
        let (mut bot, _got) = in_place(full(), "sit chair\nsay hello\nsay again\n");
        assert_eq!(bot.startup_rest(), Ok(true));
        assert!(asked(&mut bot).is_empty());
        assert!(script_is_over(&bot));
        assert_eq!(bot.startup_rest(), Ok(false));
        assert!(asked(&mut bot).is_empty());
        // The bot goes on taking commands.
        assert!(ok(&mut bot, "status").starts_with("connected"));
        // A command that fails later stops it as well.
        let seat = Uuid::from_bytes([9; 16]);
        let (mut bot, got) = in_place(full(), &format!("sit {seat}\npersist\n"));
        assert_eq!(bot.startup_rest(), Ok(true));
        assert!(bot.commands.sit_failed("there is no such object").is_some());
        assert_eq!(bot.startup_rest(), Ok(true));
        assert!(script_is_over(&bot));
        // Its `persist` was never given.
        assert_eq!(got.asked(), []);
    }

    #[test]
    fn a_setting_command_in_the_rest_that_is_refused_stops_the_script_only() {
        let (mut bot, _got) = in_place(full(), "say hello\nautoreply pause soon\nsay again\n");
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(asked(&mut bot), [said("hello")]);
        assert!(script_is_over(&bot));
    }

    #[test]
    fn quit_in_the_script_stops_the_bot() {
        let (mut bot, _got) = in_place(full(), "say done\nshutdown\nsay never\n");
        assert_eq!(bot.startup_rest(), Err(EXIT_OK));
        assert_eq!(asked(&mut bot), [said("done")]);
        assert!(bot.stopping);
        // Nothing of the script comes after it: only its answer is taken.
        assert_eq!(bot.startup_rest(), Ok(true));
        assert!(script_is_over(&bot));
        assert_eq!(bot.startup_rest(), Ok(false));
        assert!(asked(&mut bot).is_empty());
    }

    #[test]
    fn the_operator_acting_first_gives_the_rest_up_and_keeps_the_settings() {
        for line in ["tp\t128\t128\t25\tHome", "persist\tcfg\tcfg", "home"] {
            let (mut bot, _got) = scripted_with(full(), "rlv mode on\nsay hello\npersist\n");
            assert!(bot.script.waiting(), "{line}");
            let _answer = send(&mut bot, line);
            asked(&mut bot);
            assert!(script_is_over(&bot), "{line}");
            assert_eq!(bot.startup_rest(), Ok(false), "{line}");
            assert!(asked(&mut bot).is_empty(), "{line}");
            assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"), "{line}");
        }
        // A forced RLV movement gives it up as the operator's does.
        let (mut bot, _got) = scripted_with(full(), "rlv mode on\nsay hello\n");
        says(&mut bot, &collar(), "@unsit=force");
        assert!(script_is_over(&bot));
        // A command that moves nothing, or is refused, leaves it waiting.
        let (mut bot, got) = scripted_with(full(), "rlv mode on\nsay hello\npersist\n");
        for line in ["status", "say\thi", "sit\tchair", "rlv\tmode\toff"] {
            let _answer = send(&mut bot, line);
            assert!(bot.script.waiting(), "{line}");
        }
        // So does a movement of a handler's own: bringing the avatar to
        // its place is what the script waits for.
        got.give("stand");
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(moves(&got).len(), 1);
        assert!(bot.script.waiting());
        // And a `persist` that the handler refuses.
        let (handler, got) = recording("keeper", &[]);
        got.own("persist", Err("the avatar is not connected to a region"));
        let config = Config {
            startup: script("say hello\n"),
            ..full()
        };
        let mut bot = bot_with(config, vec![handler]);
        bot.startup_head(Instant::now()).unwrap();
        assert_eq!(refused(&mut bot, "persist\tcur\tchair"), "the avatar is not connected to a region");
        assert!(bot.script.waiting());
    }

    #[test]
    fn a_running_script_is_not_stopped_by_the_operator_or_by_its_own_persist() {
        let (mut bot, got) = in_place(full(), "tp 128 128 25 Home\npersist cfg cfg\nsay hello\n");
        assert_eq!(bot.startup_rest(), Ok(true));
        asked(&mut bot);
        // The operator's commands while the teleport is on its way.
        assert!(ok(&mut bot, "status").starts_with("connected"));
        assert!(matches!(command(&mut bot, "say\thi"), Response::Ok(_)));
        assert!(matches!(command(&mut bot, "persist\tcfg\tcfg"), Response::Ok(_)));
        assert_eq!(asked(&mut bot), [said("hi")]);
        assert!(bot.script.running());
        assert_eq!(bot.startup_rest(), Ok(false));
        // The script goes on where it was, through its own persist.
        bot.commands.arrived("Home");
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(asked(&mut bot), [said("hello")]);
        assert!(script_is_over(&bot));
        // Both persists were the handler's to answer, as the operator's.
        let persist = Request::decode(b"persist\tcfg\tcfg").unwrap();
        assert_eq!(
            got.asked(),
            [(persist.clone(), commands::Origin::Operator), (persist, commands::Origin::Operator)]
        );
    }

    #[test]
    fn the_script_is_carried_out_once_in_a_run() {
        // Done, then the session is lost and the bot logs in again.
        let (mut bot, got) = in_place(full(), "say hello\n");
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(asked(&mut bot), [said("hello")]);
        bot.drop_session();
        raise_placed(&mut bot, &got);
        assert_eq!(bot.startup_rest(), Ok(false));
        assert!(asked(&mut bot).is_empty());
        assert!(script_is_over(&bot));
        // Stopped by a session loss in the middle: not taken up again.
        let (mut bot, got) = in_place(full(), "tp 128 128 25 Home\nsit ground\n");
        assert_eq!(bot.startup_rest(), Ok(true));
        asked(&mut bot);
        bot.drop_session();
        assert_eq!(bot.startup_rest(), Ok(true));
        assert!(script_is_over(&bot));
        raise_placed(&mut bot, &got);
        assert_eq!(bot.startup_rest(), Ok(false));
        assert!(asked(&mut bot).is_empty());
    }

    #[test]
    fn a_session_lost_before_the_placement_is_reached_keeps_the_rest_waiting() {
        let (mut bot, got) = scripted_with(full(), "rlv mode on\nsay hello\n");
        bot.drop_session();
        assert!(bot.script.waiting());
        assert_eq!(bot.startup_rest(), Ok(false));
        // The next login gets the avatar in place.
        raise_placed(&mut bot, &got);
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(asked(&mut bot), [said("hello")]);
    }

    // ------------------------------------------------- sleep in the script

    /// The lines of the startup script in the operator log since the last
    /// look.
    fn script_lines() -> Vec<String> {
        commands::take_log()
            .into_iter()
            .filter(|line| line.starts_with("startup:"))
            .collect()
    }

    #[test]
    fn the_lines_of_the_script_in_the_log_are_as_before() {
        commands::take_log();
        let (mut bot, _got) = in_place(full(), "say one\n# two\nsay two\nsay three\n");
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(
            script_lines(),
            [
                "startup: the avatar is in place; carrying out the rest of the startup script",
                "startup: line 1: say one",
                "startup: line 1 done",
                "startup: line 3: say two",
                "startup: line 3 done",
                "startup: line 4: say three",
                "startup: line 4 done",
                "startup: the script is done",
            ]
        );
    }

    #[test]
    fn a_sleep_lets_its_time_pass_between_two_commands() {
        // Scenarios "Time passes" of "Sleep command" and "In the log" of
        // "Sleep is no setting command".
        let (mut bot, _got) = in_place(full(), "say one\n\nsleep 5s\nsay two\n");
        script_lines();
        let start = Instant::now();
        assert_eq!(bot.startup_rest_at(start), Ok(true));
        assert_eq!(asked(&mut bot), [said("one")]);
        assert_eq!(
            script_lines(),
            ["startup: line 1: say one", "startup: line 1 done", "startup: line 3: sleep 5s"]
        );
        // The loop wakes at the end of the sleep.
        assert_eq!(bot.next_deadline(), Some(start + Duration::from_secs(5)));
        assert!(bot.script.running());
        assert_eq!(bot.startup_rest_at(start + Duration::from_millis(4999)), Ok(false));
        assert!(asked(&mut bot).is_empty());
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(5)), Ok(true));
        assert_eq!(asked(&mut bot), [said("two")]);
        assert_eq!(
            script_lines(),
            [
                "startup: line 3 done",
                "startup: line 4: say two",
                "startup: line 4 done",
                "startup: the script is done"
            ]
        );
        assert!(script_is_over(&bot));
        assert_eq!(bot.next_deadline(), None);
    }

    #[test]
    fn a_sleep_of_no_time_lets_none_pass() {
        // Scenario "A sleep of no time".
        let (mut bot, _got) = in_place(full(), "sleep 0\nsay hello\n");
        assert_eq!(bot.startup_rest_at(Instant::now()), Ok(true));
        assert_eq!(asked(&mut bot), [said("hello")]);
        assert!(script_is_over(&bot));
    }

    #[test]
    fn a_sleep_goes_on_over_a_lost_session() {
        // Scenario "Session lost meanwhile" of "A sleep needs no grid".
        let (mut bot, got) = in_place(full(), "sleep 30s\nsay back\n");
        let start = Instant::now();
        assert_eq!(bot.startup_rest_at(start), Ok(true));
        bot.drop_session();
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(10)), Ok(false));
        // In a region again ten seconds later: nothing ends the sleep early.
        raise_placed(&mut bot, &got);
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(20)), Ok(false));
        assert!(asked(&mut bot).is_empty());
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(30)), Ok(true));
        assert_eq!(asked(&mut bot), [said("back")]);
    }

    #[test]
    fn a_command_due_after_a_sleep_is_refused_as_it_is_then() {
        // Scenario "Kicked in a sleep" of "Sleep is no setting command".
        let (mut bot, _got) = in_place(full(), "sleep 30s\nsay back\nsay never\n");
        let start = Instant::now();
        assert_eq!(bot.startup_rest_at(start), Ok(true));
        bot.drop_session();
        bot.grid_mut().offline = true;
        script_lines();
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(30)), Ok(true));
        assert!(asked(&mut bot).is_empty());
        assert!(script_is_over(&bot));
        let lines = script_lines();
        assert_eq!(lines[..2], ["startup: line 1 done", "startup: line 2: say back"]);
        assert_eq!(
            lines[2],
            format!(
                "startup: line 2 refused: {}; the startup script stops here: 1 command after it will not be carried out",
                russel_protocol::session::NOT_CONNECTED
            )
        );
    }

    #[test]
    fn a_sleep_leaves_the_override_in_place() {
        // Scenario "Override kept".
        let (mut bot, _got) = in_place(full(), "rlv mode on\nsay hi\nrlv mode override\nsleep 5s\nsay again\n");
        let start = Instant::now();
        assert_eq!(bot.startup_rest_at(start), Ok(true));
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(5)), Ok(true));
        assert_eq!(asked(&mut bot), [said("hi"), said("again")]);
        // The `say` after the sleep was the one it let through.
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"));
    }

    #[test]
    fn a_sleep_ends_when_the_bot_stops() {
        // Scenario "Stopping".
        let (mut bot, _got) = in_place(full(), "sleep 10m\nsay never\n");
        let start = Instant::now();
        assert_eq!(bot.startup_rest_at(start), Ok(true));
        assert_eq!(bot.next_deadline(), Some(start + Duration::from_secs(600)));
        let (reply, _answer) = mpsc::channel();
        // Not logged in: the bot exits at once.
        assert!(matches!(bot.control(Request::Shutdown, reply, start), Flow::Exit(EXIT_OK)));
        assert_eq!(bot.next_deadline(), None);
        assert!(bot.script_task.is_none());
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(600)), Ok(false));
        assert!(asked(&mut bot).is_empty());
    }

    #[test]
    fn a_sleep_at_the_head_ends_it() {
        // Scenario "A sleep at the head" of "Sleep is no setting command".
        let (mut bot, got) = scripted_with(full(), "rlv mode on\nsleep 5s\nperms autoaccept tp \"Jane Doe\"\n");
        got.own("perms", Ok("autoaccept tp: Jane Doe"));
        // RLV is on before the login; the rest waits for the placement.
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"));
        assert!(bot.script.waiting());
        let start = Instant::now();
        assert_eq!(bot.startup_rest_at(start), Ok(false));
        raise_placed(&mut bot, &got);
        assert_eq!(bot.startup_rest_at(start), Ok(true));
        assert!(got.asked().is_empty());
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(5)), Ok(true));
        let perms = Request::decode(b"perms\tautoaccept\ttp\tJane Doe").unwrap();
        assert_eq!(got.asked(), [(perms, commands::Origin::Operator)]);
        assert!(script_is_over(&bot));
    }

    #[test]
    fn a_touch_of_a_prim_of_a_hud_shown_after_the_script_started() {
        // Scenario "A HUD shown after the script started" of "A touch
        // waits for an attachment".
        use russel_protocol::session::{Placement, Thing};
        use russel_protocol::surroundings::Sighting;
        use russel_protocol::udp::messages::{Click, Properties};
        let (item, root, play) = (Uuid::from_bytes([0x64; 16]), Uuid::from_bytes([40; 16]), Uuid::from_bytes([41; 16]));
        let text = format!("touch {item} --prim Play --face 3\nsay ready\n");
        let (mut bot, _got) = in_place(bare(), &text);
        script_lines();
        let start = Instant::now();
        assert_eq!(bot.startup_rest_at(start), Ok(true));
        // The inventory is asked whether the UUID is an item: an object.
        let jobs = std::mem::take(&mut bot.grid_mut().jobs);
        let [(job, _, inventory::What::Items(ids))] = &jobs[..] else {
            panic!("expected the item asked for, got {jobs:?}")
        };
        assert_eq!(ids, &vec![item]);
        let found = inventory::Item {
            id: item,
            name: "Player".to_string(),
            asset_type: inventory::ASSET_OBJECT,
            ..inventory::Item::default()
        };
        inventory_answered(&mut bot, *job, Ok(inventory::Outcome::Items(vec![found])));
        assert!(asked(&mut bot).is_empty(), "waits for the HUD");
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(1)), Ok(false));
        // Shown 3 seconds after the script started, its prims named.
        let grid = bot.grid_mut();
        for (prim, other) in [(root, play), (play, root)] {
            let thing = Thing {
                placement: Placement::Hud,
                prims: vec![prim, other],
                distance: Some(0.0),
            };
            grid.things.push((prim, thing));
        }
        let own = grid.own;
        grid.sightings = [(root, 40, "Player"), (play, 41, "Play")]
            .map(|(object, local_id, name)| Sighting {
                object,
                local_id,
                distance: 0.0,
                position: [0.0; 3],
                flags: 0,
                attachment: true,
                child: object == play,
                parent: Some(if object == play { root } else { own }),
                properties: Some(Properties {
                    object,
                    owner: own,
                    group: Uuid::nil(),
                    name: name.to_string(),
                    description: String::new(),
                }),
            })
            .to_vec();
        grid.worn = vec![(root, item)];
        let shown = start + Duration::from_secs(3);
        hear_at(&mut bot, SessionEvent::Attached { item, point: 31 }, shown);
        assert_eq!(asked(&mut bot), [commands::testing::Call::Touch(play)]);
        assert_eq!(
            bot.grid_mut().clicks,
            [Click {
                face: 3,
                ..Click::default()
            }]
        );
        // The script goes on.
        assert_eq!(bot.startup_rest_at(shown), Ok(true));
        assert_eq!(asked(&mut bot), [said("ready")]);
        assert!(script_is_over(&bot));
    }

    #[test]
    fn a_sleep_between_a_sit_and_a_touch() {
        // Scenario "A sleep between two commands" of "Commands the script
        // takes": the script of the README's example.
        let (seat, button) = (Uuid::from_bytes([9; 16]), Uuid::from_bytes([10; 16]));
        let text = format!("sit {seat}\nsleep 5s\ntouch {button}\n");
        let (mut bot, _got) = in_place(full(), &text);
        // The button is an object the bot knows.
        let button_thing = russel_protocol::session::Thing {
            placement: russel_protocol::session::Placement::InWorld,
            prims: vec![button],
            distance: Some(2.0),
        };
        bot.grid_mut().things.push((button, button_thing));
        script_lines();
        let start = Instant::now();
        assert_eq!(bot.startup_rest_at(start), Ok(true));
        assert_eq!(asked(&mut bot), [commands::testing::Call::Sit(seat)]);
        // Seated two seconds later.
        let seated = start + Duration::from_secs(2);
        bot.commands.seated(seat);
        assert_eq!(bot.startup_rest_at(seated), Ok(true));
        assert_eq!(bot.next_deadline(), Some(seated + Duration::from_secs(5)));
        assert_eq!(bot.startup_rest_at(seated + Duration::from_millis(4999)), Ok(false));
        assert!(asked(&mut bot).is_empty());
        assert_eq!(bot.startup_rest_at(seated + Duration::from_secs(5)), Ok(true));
        assert_eq!(asked(&mut bot), [commands::testing::Call::Touch(button)]);
        assert_eq!(
            script_lines(),
            [
                format!("startup: line 1: sit {seat}"),
                format!("startup: line 1 answered: seated on {seat}"),
                "startup: line 2: sleep 5s".to_string(),
                "startup: line 2 done".to_string(),
                format!("startup: line 3: touch {button}"),
                "startup: line 3 done".to_string(),
                "startup: the script is done".to_string(),
            ]
        );
    }

    #[test]
    fn a_sleep_sent_as_a_command_is_refused_at_once() {
        // Scenario "From the control socket" of "Where sleep is taken".
        let (mut bot, got) = in_place(full(), "");
        commands::take_refusals();
        let reason = refused(&mut bot, "sleep\t5s");
        assert_eq!(reason, commands::SLEEP_WHERE);
        assert!(
            reason.contains("startup script") && reason.contains("action of a handler"),
            "{reason}"
        );
        assert_eq!(commands::take_refusals(), [format!("control: sleep refused: {reason}")]);
        assert_eq!(bot.next_deadline(), None);
        // A handler written in Rust that gives one gets the error at once.
        got.give("sleep\t5s");
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(got.answers(), [Response::Error(commands::SLEEP_WHERE.to_string())]);
        assert_eq!(commands::take_refusals(), Vec::<String>::new());
    }

    // ------------------------------------------------------------- spawn

    #[test]
    fn a_spawned_teleport_is_answered_spawned_and_ends_by_itself() {
        // Scenarios "A teleport" of "Answer of a spawned command" and
        // "Refused later" and "Session lost" of "What becomes of a spawned
        // command".
        use commands::testing::Call;
        let (mut bot, got) = recorded_by(full(), &["moved:tp"]);
        commands::take_refusals();
        assert_eq!(ok(&mut bot, "spawn\ttp\t128\t128\t25\tHome"), "spawned");
        assert_eq!(asked(&mut bot), [Call::Teleport("Home".to_string(), [128.0, 128.0, 25.0])]);
        // Carried out as the operator's own `tp`.
        let by: Vec<events::SentBy> = moves(&got).iter().map(|moved| moved.by).collect();
        assert_eq!(by, [events::SentBy::Operator]);
        bot.commands.arrived("Home");
        assert_eq!(commands::take_refusals(), Vec::<String>::new());
        // Refused later: the log has the line of the refused `tp`.
        assert_eq!(ok(&mut bot, "spawn\ttp\t128\t128\t25\tNowhere"), "spawned");
        assert!(bot.commands.teleport_failed("the region \"Nowhere\" was not found").is_some());
        assert_eq!(
            commands::take_refusals(),
            ["control: tp refused: the region \"Nowhere\" was not found"]
        );
        // The session lost meanwhile: the line of a `tp` that was waited for.
        assert_eq!(ok(&mut bot, "spawn\ttp\t128\t128\t25\tHome"), "spawned");
        bot.drop_session();
        assert_eq!(commands::take_refusals(), ["control: tp refused: the session was lost"]);
    }

    #[test]
    fn a_spawned_command_answered_at_once_has_its_own_answer() {
        // Scenarios "A command that waits for nothing", "Refused at once"
        // and "A command that needs no grid" of "Answer of a spawned
        // command".
        let (mut bot, _got) = recorded_by(full(), &[]);
        assert_eq!(command(&mut bot, "spawn\tsay\thello"), command(&mut bot, "say\thello"));
        assert_eq!(asked(&mut bot), [said("hello"), said("hello")]);
        assert_eq!(command(&mut bot, "spawn\thandler\tlist"), command(&mut bot, "handler\tlist"));
        let mut between = bot_with(full(), Vec::new());
        let reason = refused(&mut between, "spawn\tsit\tground");
        assert_eq!(reason, refused(&mut between, "sit\tground"));
        assert_eq!(reason, session::NOT_CONNECTED);
    }

    #[test]
    fn a_spawned_im_answers_as_im_once_the_name_is_known() {
        // Scenarios "A name the bot knows" and "A name the grid is asked
        // for" of "Answer of a spawned command".
        use commands::testing::Call;
        let (mut bot, _got) = recorded_by(full(), &[]);
        let jane = jane_id();
        let answer = send(&mut bot, "im\tJane Doe\thi");
        let [Call::Find(query, _)] = asked(&mut bot)[..] else {
            panic!("a lookup")
        };
        bot.avatars_found(query, &[(jane, "Jane Doe".to_string())], Instant::now());
        assert_eq!(answer.try_recv(), Ok(Response::Ok(Some(format!("sent to Jane Doe <{jane}>")))));
        asked(&mut bot);
        assert_eq!(ok(&mut bot, "spawn\tim\tJane Doe\tagain"), format!("sent to Jane Doe <{jane}>"));
        assert_eq!(asked(&mut bot), [Call::Im(jane, "again".to_string())]);
        // A name the bot has not learned: looked up, and the message goes
        // out once the grid has answered.
        let john = Uuid::from_bytes([0x4A; 16]);
        assert_eq!(ok(&mut bot, "spawn\tim\tJohn Roe\thi"), "spawned");
        let [Call::Find(query, _)] = asked(&mut bot)[..] else {
            panic!("a lookup")
        };
        bot.avatars_found(query, &[(john, "John Roe".to_string())], Instant::now());
        assert_eq!(asked(&mut bot), [Call::Im(john, "hi".to_string())]);
    }

    #[test]
    fn a_spawned_group_command_is_refused_at_once_or_answered_spawned() {
        // Scenarios "Refused at once" and "A command that waits" of
        // "Answer of a spawned command", for the `group` commands.
        use crate::groups::testing::{dancers, profile};
        use commands::testing::Call;
        let (mut bot, _got) = recorded_by(full(), &[]);
        let builders = in_builders(&mut bot);
        asked(&mut bot);
        // A group the avatar is not in.
        let reason = refused(&mut bot, &format!("spawn\tgroup\tleave\t{dancers}", dancers = dancers()));
        assert_eq!(reason, refused(&mut bot, &format!("group\tleave\t{}", dancers())));
        assert!(reason.contains("not in the group"), "{reason}");
        // A group with closed enrollment, whose profile the bot has.
        let club = Uuid::from_bytes([0xC1; 16]);
        let answer = send(&mut bot, &format!("group\tjoin\t{club}"));
        assert_eq!(asked(&mut bot), [Call::GroupProfile(club)]);
        hear(&mut bot, SessionEvent::GroupProfile(profile(club, "Club", 0, false)));
        let Ok(Response::Error(first)) = answer.try_recv() else {
            panic!("a refusal")
        };
        let reason = refused(&mut bot, &format!("spawn\tgroup\tjoin\t{club}"));
        assert_eq!(reason, first);
        assert!(reason.contains("takes an invitation"), "{reason}");
        assert_eq!(asked(&mut bot), []);
        // One that waits for the grid: spawned, and carried out.
        assert_eq!(ok(&mut bot, "spawn\tgroup\tactivate\tBuilders"), "spawned");
        assert_eq!(asked(&mut bot), [Call::Activate(builders)]);
    }

    #[test]
    fn a_spawned_attach_is_refused_at_once_or_answered_spawned() {
        // Scenarios "Refused at once" and "A command that waits" of
        // "Answer of a spawned command", for a command that asks the
        // inventory.
        use commands::testing::Call;
        let (mut bot, _got) = recorded_by(full(), &[]);
        // A body part that is none: refused before the worker is asked.
        let reason = refused(&mut bot, "spawn\tattach\tObjects/Radio\telbow");
        assert_eq!(reason, refused(&mut bot, "attach\tObjects/Radio\telbow"));
        assert!(reason.contains("not an attachment point"), "{reason}");
        assert!(bot.grid_mut().jobs.is_empty());
        // An item the worker is asked for: spawned, and attached once it
        // answers.
        assert_eq!(ok(&mut bot, "spawn\tattach\tObjects/Radio\tleft hand"), "spawned");
        let (job, _, _) = bot.grid_mut().jobs.remove(0);
        assert!(bot.grid_mut().jobs.is_empty());
        let radio = inventory::Item {
            id: Uuid::from_bytes([0x7a; 16]),
            name: "Radio".to_string(),
            asset_type: inventory::ASSET_OBJECT,
            inv_type: inventory::ASSET_OBJECT,
            flags: 5,
            asset_id: Uuid::from_bytes([0x7b; 16]),
            ..inventory::Item::default()
        };
        testing::inventory_answered(&mut bot, job, Ok(inventory::Outcome::Found(radio.clone())));
        assert_eq!(asked(&mut bot), [Call::Attach(radio, 5)]);
    }

    #[test]
    fn a_spawned_scan_friends_or_profile_is_refused_at_once_or_answered_spawned() {
        // The same scenarios for the commands that look at what the bot
        // is told bit by bit.
        use commands::testing::Call;
        let mut offline = bot(full());
        let mut bot = among_others(&[]);
        // An argument `scan` does not take: refused before it waits.
        let reason = refused(&mut bot, "spawn\tscan\t-x");
        assert_eq!(reason, refused(&mut bot, "scan\t-x"));
        assert!(reason.contains("`-x`"), "{reason}");
        // `friends` between logins.
        assert_eq!(refused(&mut offline, "spawn\tfriends"), session::NOT_CONNECTED);
        // `scan avatars` and `profile` by a UUID: spawned, and written
        // once the look answers them.
        bot.commands.take_told();
        let jane = Uuid::from_bytes([1; 16]);
        assert_eq!(ok(&mut bot, "spawn\tscan\tavatars"), "spawned");
        assert_eq!(ok(&mut bot, &format!("spawn\tprofile\t{jane}")), "spawned");
        assert_eq!(asked(&mut bot), [Call::Profile(jane)]);
        assert_eq!(bot.commands.take_told(), [] as [String; 0]);
        let profile = profile::Profile {
            id: jane,
            ..profile::testing::full()
        };
        bot.commands.profile_received(profile);
        bot.scan_objects(Instant::now() + commands::LOOKUP_LIMIT);
        assert_eq!(
            bot.commands.take_told(),
            [
                "control: scan avatars: 1 listed; 1 without a name after 10 s".to_string(),
                format!("control: profile of {jane}"),
            ]
        );
    }

    #[test]
    fn a_spawned_command_is_held_and_exempted_as_itself() {
        // Scenario "The exempt command" of "Spawn prefix".
        use commands::testing::Call;
        let (mut bot, got) = recorded_by(rlv_on(), &[]);
        says(&mut bot, &collar(), "@tploc=n");
        assert!(refused(&mut bot, "spawn\ttp\t128\t128\t25\tHome").contains("tploc"));
        assert_eq!(asked(&mut bot), []);
        ok(&mut bot, "rlv\tmode\toverride");
        assert_eq!(ok(&mut bot, "spawn\ttp\t128\t128\t25\tHome"), "spawned");
        assert_eq!(asked(&mut bot), [Call::Teleport("Home".to_string(), [128.0, 128.0, 25.0])]);
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"));
        // A handler's spawned command is answered `spawned`, and leaves
        // the override in force where it is.
        ok(&mut bot, "rlv\tmode\toverride");
        got.give_as(TP_HOME_SPAWNED, Standing::Exempt);
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(got.answers(), [Response::Ok(Some("spawned".to_string()))]);
        assert_eq!(asked(&mut bot), [Call::Teleport("Home".to_string(), [128.0, 128.0, 25.0])]);
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
    }

    const TP_HOME_SPAWNED: &str = "spawn\ttp\t128\t128\t25\tHome";

    #[test]
    fn a_spawned_command_of_the_script_lets_the_next_start_at_once() {
        // Scenario "Not waited for" of "Spawn in the script": the Radio
        // is still looked up when the avatar says `ready`.
        let (mut bot, _got) = in_place(full(), "spawn attach \"Bot gear/Radio\"\nsay ready\n");
        script_lines();
        assert_eq!(bot.startup_rest(), Ok(true));
        assert_eq!(asked(&mut bot), [said("ready")]);
        assert_eq!(bot.grid_mut().jobs.len(), 1);
        assert!(script_is_over(&bot));
        assert_eq!(
            script_lines()[1..],
            [
                "startup: line 1 answered: spawned",
                "startup: line 2: say ready",
                "startup: line 2 done",
                "startup: the script is done",
            ]
        );
    }

    #[test]
    fn a_spawned_command_of_the_script_refused_later_does_not_stop_it() {
        // Scenario "Refused later" of "Spawn in the script".
        let (mut bot, _got) = in_place(full(), "spawn tp 128 128 25 Nowhere\nsleep 10s\nsay hello\n");
        commands::take_refusals();
        let start = Instant::now();
        assert_eq!(bot.startup_rest_at(start), Ok(true));
        assert!(bot.commands.teleport_failed("the region \"Nowhere\" was not found").is_some());
        assert_eq!(bot.startup_rest_at(start + Duration::from_secs(10)), Ok(true));
        assert_eq!(asked(&mut bot)[1..], [said("hello")]);
        assert!(script_is_over(&bot));
        assert_eq!(
            commands::take_refusals(),
            ["control: tp refused: the region \"Nowhere\" was not found"]
        );
    }

    #[test]
    fn a_spawned_command_of_the_script_refused_at_once_stops_it() {
        // Scenario "Refused at once" of "Spawn in the script".
        let (mut bot, _got) = in_place(full(), "spawn sit chair\nsay hello\n");
        script_lines();
        assert_eq!(bot.startup_rest(), Ok(true));
        assert!(asked(&mut bot).is_empty());
        assert!(script_is_over(&bot));
        let lines = script_lines();
        assert!(lines[1].starts_with("startup: line 1 refused: \"chair\""), "{lines:?}");
    }

    #[test]
    fn a_setting_command_behind_spawn_is_one_of_the_head() {
        // Scenario "A setting command behind spawn" of "Spawn in the
        // script": RLV is on before the first login.
        let (mut bot, _got) = scripted_with(full(), "spawn rlv mode on\nsay hi\n");
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"));
        assert!(bot.script.waiting());
    }

    // ------------------------------- instant messages, groups and dialogs

    /// A bot on a simulator that takes everything.
    fn on_grid(config: Config) -> Bot {
        let mut bot = bot(config);
        bot.grid = Some(commands::testing::FakeGrid::default());
        bot
    }

    fn jane_id() -> Uuid {
        Uuid::from_bytes([0x1a; 16])
    }

    fn im_from(id: Uuid, name: &str, text: &str) -> SessionEvent {
        SessionEvent::InstantMessage(session::Message {
            kind: "im".to_string(),
            source: session::Source::Avatar {
                id,
                name: name.to_string(),
            },
            sent_at: None,
            text: text.to_string(),
        })
    }

    fn janes(text: &str) -> SessionEvent {
        im_from(jane_id(), "Jane Doe", text)
    }

    /// The automatic answers sent since the last call.
    fn answers(bot: &mut Bot) -> Vec<(Uuid, String)> {
        let calls = std::mem::take(&mut bot.grid.as_mut().unwrap().calls);
        calls
            .into_iter()
            .filter_map(|call| match call {
                commands::testing::Call::AutoIm(to, text) => Some((to, text)),
                _ => None,
            })
            .collect()
    }

    fn pair(kind: &str, text: &str) -> (String, String) {
        (kind.to_string(), text.to_string())
    }

    fn in_builders(bot: &mut Bot) -> Uuid {
        let builders = crate::groups::testing::builders();
        let groups = vec![crate::groups::testing::member(builders, "Builders", 0, true)];
        hear(bot, SessionEvent::Groups(groups));
        builders
    }

    fn group_line(group: Uuid, text: &str) -> SessionEvent {
        SessionEvent::GroupChat {
            session: group,
            from: jane_id(),
            name: "Jane Doe".into(),
            text: text.into(),
        }
    }

    #[test]
    fn a_line_the_bot_says_carries_its_own_name() {
        let mut bot = on_grid(full());
        let builders = in_builders(&mut bot);
        hear(&mut bot, group_line(builders, "first"));
        let answer = send(&mut bot, "group\tchat\tBuilders\thi");
        hear(
            &mut bot,
            SessionEvent::GroupSession {
                group: builders,
                ok: true,
                error: String::new(),
            },
        );
        assert_eq!(
            answer.try_recv().unwrap(),
            Response::Ok(Some(format!("said in \"Builders\" <{builders}>")))
        );
        bot.take_transactions(Instant::now());
        let records = bot.recorder.flush_all(Instant::now());
        let Some(Recorded::Group(said)) = records.last() else {
            panic!("{records:?}")
        };
        assert_eq!(said.kind, grouplog::Kind::ChatOut);
        assert_eq!(said.avatar_name, format!("{} {}", bot.config.first_name, bot.config.last_name));
    }

    #[test]
    fn group_list_info_and_invitations_never_use_up_an_override() {
        let mut bot = on_grid(rlv_on());
        in_builders(&mut bot);
        ok(&mut bot, "rlv\tmode\toverride");
        for line in ["group\tlist", "group\tinvitations"] {
            command(&mut bot, line);
            assert!(ok(&mut bot, "rlv\tstatus").contains("rlv: override"), "{line}");
        }
        send(&mut bot, "group\tinfo\tBuilders");
        assert!(ok(&mut bot, "rlv\tstatus").contains("rlv: override"));
        send(&mut bot, "group\tactivate\tBuilders");
        assert!(ok(&mut bot, "rlv\tstatus").contains("rlv: on"));
    }

    fn yes_or_no(channel: i32) -> SessionEvent {
        SessionEvent::Dialog(crate::dialogs::testing::menu(channel, &["Yes", "No"]))
    }

    // ------------------------------------------------- group chat events

    /// The `group` events, and what the bot says in a group on command.
    const GROUP: [&str; 3] = ["group:chat", "group:notice", "sent:group"];

    /// A bot on a simulator that takes everything, in `Builders`, with a
    /// recording handler for the group events.
    fn in_a_group(config: Config) -> (Bot, Recording, Uuid) {
        let (handler, got) = recording("recorder", &GROUP);
        let mut bot = bot_with(config, vec![handler]);
        bot.grid = Some(commands::testing::FakeGrid::default());
        let builders = in_builders(&mut bot);
        (bot, got, builders)
    }

    /// The `group` events the handler was handed since the last look.
    fn heard_in_groups(got: &Recording) -> Vec<events::GroupHeard> {
        let heard = |event| match event {
            events::Event::Group(heard) => Some(heard),
            _ => None,
        };
        got.events().into_iter().filter_map(heard).collect()
    }

    /// The names of the events the handler was handed since the last
    /// look, with the text of each.
    fn group_events(got: &Recording) -> Vec<(&'static str, String)> {
        let named = |event: events::Event| {
            let text = match &event {
                events::Event::Group(heard) => heard.text.clone(),
                events::Event::SentGroup(sent) => sent.text.clone(),
                other => panic!("{other:?}"),
            };
            (event.name(), text)
        };
        got.events().into_iter().map(named).collect()
    }

    fn fired(name: &'static str, text: &str) -> (&'static str, String) {
        (name, text.to_string())
    }

    /// A notice of `Builders` that Jane sent, live unless `sent_at` says
    /// when it was stored.
    fn notice(group: Uuid, sender: Option<Uuid>, text: &str, item: Option<&str>, sent_at: Option<u32>) -> SessionEvent {
        let mut bucket = crate::grouplog::testing::bucket(item);
        bucket[2..18].copy_from_slice(group.as_bytes());
        SessionEvent::GroupNotice {
            group,
            sender,
            name: "Jane Doe".into(),
            text: text.into(),
            bucket,
            sent_at,
        }
    }

    /// The grid lets the avatar into the chat session of `group`.
    fn session_entered(bot: &mut Bot, group: Uuid) {
        let entered = SessionEvent::GroupSession {
            group,
            ok: true,
            error: String::new(),
        };
        hear(bot, entered);
    }

    /// The rows the group file gets for what was recorded since the last
    /// call, without their times.
    fn group_rows(bot: &mut Bot) -> Vec<String> {
        bot.take_transactions(Instant::now());
        let row = |recorded| match recorded {
            Recorded::Group(message) => {
                let row = message.row();
                let (_, rest) = row.split_once('\t').expect("a row with columns");
                Some(rest.trim_end().to_string())
            }
            _ => None,
        };
        bot.recorder.flush_all(Instant::now()).into_iter().filter_map(row).collect()
    }

    #[test]
    fn someone_speaks_in_a_group() {
        // Scenario "Someone speaks in a group" of "Group chat events".
        let (mut bot, got, builders) = in_a_group(full());
        hear(&mut bot, group_line(builders, "anyone around?"));
        let handed = got.events();
        let [event @ events::Event::Group(heard)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!(event.name(), "group:chat");
        assert_eq!((heard.group.uuid, heard.group.name.as_deref()), (builders, Some("Builders")));
        let sender = heard.sender.as_ref().expect("the line names who said it");
        assert_eq!((sender.uuid, sender.name.as_deref()), (jane_id(), Some("Jane Doe")));
        assert_eq!(heard.text, "anyone around?");
        assert_eq!((heard.subject.as_deref(), heard.offline, heard.sent_at), (None, false, None));
        // Nothing is said or sent for it.
        assert_eq!(asked(&mut bot), []);
        assert_eq!(group_records(&mut bot), [pair("chat", "anyone around?")]);
    }

    #[test]
    fn first_line_of_a_session() {
        // Scenario "First line of a session": the grid offers the session
        // with its first line, and both lines fire, in their order.
        let (mut bot, got, builders) = in_a_group(full());
        hear(&mut bot, SessionEvent::GroupSessionOffered(builders));
        hear(&mut bot, group_line(builders, "hello"));
        hear(&mut bot, group_line(builders, "anyone?"));
        assert_eq!(group_events(&got), [fired("group:chat", "hello"), fired("group:chat", "anyone?")]);
    }

    #[test]
    fn display_name_not_known_yet() {
        // Scenario "Display name not known yet": the event does not wait
        // for the lookup the message log asks for.
        let (mut bot, got, builders) = in_a_group(full());
        hear(&mut bot, group_line(builders, "hello"));
        let heard = heard_in_groups(&got);
        let sender = heard[0].sender.as_ref().unwrap();
        assert_eq!((sender.name.as_deref(), sender.display_name.as_deref()), (Some("Jane Doe"), None));
        // Once the grid has named her, the next line carries the name.
        let names = names::Names {
            legacy: "Jane Doe".into(),
            display: "Janey".into(),
        };
        bot.names_resolved(vec![(jane_id(), names)], vec![], Instant::now());
        hear(&mut bot, group_line(builders, "again"));
        let heard = heard_in_groups(&got);
        assert_eq!(heard[0].sender.as_ref().unwrap().display_name.as_deref(), Some("Janey"));
    }

    #[test]
    fn a_notice_fires_with_its_parts() {
        let (mut bot, got, builders) = in_a_group(full());
        // Scenario "Notice" of "Group notice events".
        hear(&mut bot, notice(builders, Some(jane_id()), "Meeting|Tonight at eight", None, None));
        let handed = got.events();
        let [event @ events::Event::Group(heard)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!(event.name(), "group:notice");
        assert_eq!(
            (heard.subject.as_deref(), heard.text.as_str()),
            (Some("Meeting"), "Tonight at eight")
        );
        assert_eq!((heard.offline, heard.attachment.as_deref(), heard.sent_at), (false, None, None));
        assert_eq!(heard.group.name.as_deref(), Some("Builders"));
        assert_eq!(heard.sender.as_ref().map(|sender| sender.uuid), Some(jane_id()));
        // Scenario "Notice with an attachment".
        hear(&mut bot, notice(builders, Some(jane_id()), "Meeting|Tonight", Some("Agenda"), None));
        assert_eq!(heard_in_groups(&got)[0].attachment.as_deref(), Some("Agenda"));
        // Scenario "Notice without a subject".
        hear(&mut bot, notice(builders, Some(jane_id()), "Tonight at eight", None, None));
        let heard = heard_in_groups(&got);
        assert_eq!((heard[0].subject.as_deref(), heard[0].text.as_str()), (None, "Tonight at eight"));
        // Scenario "Sender not named".
        hear(&mut bot, notice(builders, None, "Meeting|Tonight", None, None));
        let heard = heard_in_groups(&got);
        assert_eq!((heard[0].sender.as_ref(), heard[0].group.uuid), (None, builders));
        // Nothing is answered or taken.
        assert_eq!(asked(&mut bot), []);
    }

    #[test]
    fn a_stored_notice_says_when_it_was_sent() {
        // Scenario "Stored notice": sent an hour before the bot fetches it.
        let (mut bot, got, builders) = in_a_group(full());
        let before = wall_clock();
        let sent = u32::try_from(before).unwrap() - 3600;
        hear(&mut bot, notice(builders, Some(jane_id()), "Meeting|Tonight", None, Some(sent)));
        let heard = heard_in_groups(&got);
        assert_eq!((heard[0].offline, heard[0].sent_at), (true, Some(u64::from(sent))));
        assert!(heard[0].time >= before, "{} < {before}", heard[0].time);
        // One the grid marks as stored a moment after it was sent is live.
        let now = u32::try_from(wall_clock()).unwrap();
        hear(&mut bot, notice(builders, Some(jane_id()), "Meeting|Now", None, Some(now)));
        let heard = heard_in_groups(&got);
        assert_eq!((heard[0].offline, heard[0].sent_at), (false, None));
    }

    #[test]
    fn a_line_rlv_blocks_fires_no_event() {
        // Scenario "Blocked by RLV" of "Group messages that fire no event".
        let (mut bot, got, builders) = in_a_group(rlv_on());
        says(&mut bot, &collar(), "@recvim=n");
        hear(&mut bot, group_line(builders, "hello"));
        assert_eq!(got.events(), []);
        assert_eq!(group_records(&mut bot), [pair("chat", "(blocked by RLV: recvim)")]);
        // Scenario "A notice is never blocked".
        hear(&mut bot, notice(builders, Some(jane_id()), "Meeting|Tonight", None, None));
        assert_eq!(group_events(&got), [fired("group:notice", "Tonight")]);
        // Scenario "A group excepted".
        says(&mut bot, &collar(), "@recvim:Builders=add");
        hear(&mut bot, group_line(builders, "hello"));
        assert_eq!(group_events(&got), [fired("group:chat", "hello")]);
        // With RLV off a restriction that is kept blocks nothing.
        says(&mut bot, &collar(), "@recvim:Builders=rem");
        ok(&mut bot, "rlv\tmode\toff");
        hear(&mut bot, group_line(builders, "hello again"));
        assert_eq!(group_events(&got), [fired("group:chat", "hello again")]);
    }

    #[test]
    fn a_conference_fires_no_event() {
        // Scenario "Conference": a session that is none of the avatar's
        // groups.
        let (mut bot, got, _) = in_a_group(full());
        let conference = Uuid::from_bytes([0xCC; 16]);
        hear(&mut bot, SessionEvent::GroupSessionOffered(conference));
        hear(&mut bot, group_line(conference, "hi both"));
        assert_eq!(got.events(), []);
        assert_eq!(group_records(&mut bot), []);
    }

    #[test]
    fn the_avatars_own_line_fires_no_group_event() {
        // Scenario "The avatar's own line comes back": the session drops
        // what the grid delivers back of the avatar's own
        // (`the_avatars_own_line_and_empty_lines_are_dropped`), so the
        // line is the one `sent:group` event and the one record.
        let (mut bot, got, builders) = in_a_group(full());
        hear(&mut bot, group_line(builders, "first"));
        got.events();
        ok(&mut bot, "group\tchat\tBuilders\thi");
        assert_eq!(group_events(&got), [fired("sent:group", "hi")]);
        assert_eq!(group_records(&mut bot), [pair("chat", "first"), pair("chat_out", "hi")]);
    }

    #[test]
    fn a_line_said_in_a_group_on_command_fires_one_sent_event() {
        use events::SentBy;
        let (mut bot, got, builders) = in_a_group(full());
        hear(&mut bot, group_line(builders, "first"));
        got.events();
        // Scenario "Operator's line" of "Sent group chat events".
        ok(&mut bot, "group\tchat\tBuilders\tsee you at eight");
        let handed = got.events();
        let [event @ events::Event::SentGroup(sent)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!(event.name(), "sent:group");
        assert_eq!((sent.to.uuid, sent.to.name.as_deref()), (builders, Some("Builders")));
        assert_eq!((sent.text.as_str(), sent.by), ("see you at eight", SentBy::Operator));
        let record = event.record();
        assert_eq!(record.at(&["auto".to_string()]), events::Value::Bool(false));
        // Scenario "Owner's line through XMPP": the gateway gives the
        // command as its interface, with the group by its UUID.
        let (reply, answer) = mpsc::channel();
        let request = Request::Group(GroupRequest::Chat {
            group: builders.to_string(),
            text: "brb".to_string(),
        });
        bot.control_as(request, reply, false, Interface::Xmpp, Instant::now());
        assert!(matches!(answer.try_recv(), Ok(Response::Ok(Some(_)))));
        let handed = got.events();
        let [events::Event::SentGroup(sent)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!((sent.text.as_str(), sent.by), ("brb", SentBy::Operator));
        // The page's own command is the operator's as well.
        let (reply, _answer) = mpsc::channel();
        let request = Request::decode(b"group\tchat\tBuilders\tfrom the page").unwrap();
        bot.control_as(request, reply, true, Interface::Web, Instant::now());
        let handed = got.events();
        assert!(matches!(&handed[..], [events::Event::SentGroup(sent)] if sent.by == SentBy::Operator));
        // A handler's line says so, when the command has been carried out.
        got.give("group\tchat\tBuilders\thello");
        assert!(bot.service_handlers(Instant::now()));
        let handed = got.events();
        let [events::Event::SentGroup(sent)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!((sent.text.as_str(), sent.by), ("hello", SentBy::Handler));
        assert!(matches!(&got.answers()[..], [Response::Ok(Some(_))]));
    }

    #[test]
    fn a_line_fires_when_it_is_sent_after_the_session_was_entered() {
        // Scenario "After the session was entered": nobody has spoken in
        // `Builders` since the bot logged in.
        let (mut bot, got, builders) = in_a_group(full());
        let answer = send(&mut bot, "group\tchat\tBuilders\thello");
        assert!(answer.try_recv().is_err());
        assert_eq!(asked(&mut bot), [commands::testing::Call::StartSession(builders)]);
        bot.service_messages();
        assert_eq!(got.events(), []);
        session_entered(&mut bot, builders);
        assert!(matches!(answer.try_recv(), Ok(Response::Ok(Some(_)))));
        assert_eq!(group_events(&got), [fired("sent:group", "hello")]);
        assert_eq!(asked(&mut bot), [commands::testing::Call::GroupChat(builders, "hello".to_string())]);
    }

    #[test]
    fn a_refused_line_in_a_group_fires_no_sent_event() {
        // Scenario "Refused line": a group the avatar is not in, and a
        // collar that holds `sendim`.
        let (mut bot, got, builders) = in_a_group(rlv_on());
        hear(&mut bot, group_line(builders, "first"));
        got.events();
        let reason = refused(&mut bot, "group\tchat\tDancers\thello");
        assert!(reason.contains("Dancers"), "{reason}");
        says(&mut bot, &collar(), "@sendim=n");
        let reason = refused(&mut bot, "group\tchat\tBuilders\thello");
        assert!(reason.contains("sendim"), "{reason}");
        // A session the grid refuses.
        says(&mut bot, &collar(), "@sendim=y");
        let dancers = crate::groups::testing::dancers();
        let both = vec![
            crate::groups::testing::member(builders, "Builders", 0, true),
            crate::groups::testing::member(dancers, "Dancers", 0, false),
        ];
        hear(&mut bot, SessionEvent::Groups(both));
        let answer = send(&mut bot, "group\tchat\tDancers\thello");
        let refusal = SessionEvent::GroupSession {
            group: dancers,
            ok: false,
            error: "You are not a member".into(),
        };
        hear(&mut bot, refusal);
        assert!(matches!(answer.try_recv(), Ok(Response::Error(_))));
        assert_eq!(got.events(), []);
        assert_eq!(group_records(&mut bot), [pair("chat", "first")]);
    }

    #[test]
    fn the_group_file_gets_the_rows_it_got_before_the_events() {
        let (mut bot, _got, builders) = in_a_group(rlv_on());
        hear(&mut bot, group_line(builders, "anyone around?"));
        hear(
            &mut bot,
            notice(builders, Some(jane_id()), "Meeting|Tonight at eight", Some("Agenda"), None),
        );
        ok(&mut bot, "group\tchat\tBuilders\tsee you at eight");
        says(&mut bot, &collar(), "@recvim=n");
        hear(&mut bot, group_line(builders, "hello"));
        let own = format!("{} {}", bot.config.first_name, bot.config.last_name);
        assert_eq!(
            group_rows(&mut bot),
            [
                format!("chat\tBuilders\t{builders}\tJane Doe\t\t\t\tanyone around?"),
                format!("notice\tBuilders\t{builders}\tJane Doe\t\tMeeting\tAgenda\tTonight at eight"),
                format!("chat_out\tBuilders\t{builders}\t{own}\t\t\t\tsee you at eight"),
                format!("chat\tBuilders\t{builders}\tJane Doe\t\t\t\t(blocked by RLV: recvim)"),
            ]
        );
    }

    #[test]
    fn dialog_list_never_uses_up_an_override_and_an_answer_does() {
        let mut bot = on_grid(rlv_on());
        // The fake grid has restrictions of its own.
        let kept = &mut bot.grid.as_mut().unwrap().kept;
        kept.set(rlv::Who::Operator, "", "sendchat", None);
        hear(&mut bot, yes_or_no(0));
        hear(&mut bot, yes_or_no(1));
        assert!(refused(&mut bot, "dialog\tanswer\t1\tYes").contains("refused by RLV: sendchat"));
        ok(&mut bot, "rlv\tmode\toverride");
        for line in ["dialog\tlist", "dialog\tlist\tall"] {
            assert!(ok(&mut bot, line).starts_with("1\twaiting\t"), "{line}");
            assert!(ok(&mut bot, "rlv\tstatus").contains("rlv: override"), "{line}");
        }
        // The answer is the exempt command, and RLV is on again with it.
        assert!(ok(&mut bot, "dialog\tanswer\t1\tYes").contains("answered dialog 1"));
        assert!(ok(&mut bot, "rlv\tstatus").contains("rlv: on"));
        let calls = std::mem::take(&mut bot.grid.as_mut().unwrap().calls);
        let vendor = crate::dialogs::testing::VENDOR;
        assert_eq!(calls, [commands::testing::Call::AnswerDialog(vendor, 0, 0, "Yes".into())]);
        // On another channel the restriction does not hold an answer back.
        assert!(ok(&mut bot, "dialog\tanswer\t2\t\t1").contains("with \"No\""));
    }

    #[test]
    fn the_pages_own_dialog_list_is_not_logged_and_leaves_an_override() {
        let mut bot = on_grid(rlv_on());
        hear(&mut bot, yes_or_no(5));
        bot.commands.take_told();
        commands::take_refusals();
        ok(&mut bot, "rlv\tmode\toverride");
        for line in ["dialog\tlist", "dialog\tlist\tall"] {
            let (reply, answer) = mpsc::channel();
            let request = Request::decode(line.as_bytes()).unwrap();
            bot.control_as(request, reply, true, Interface::Web, Instant::now());
            assert!(matches!(answer.try_recv(), Ok(Response::Ok(Some(text))) if text.starts_with("1\twaiting\t")));
        }
        assert_eq!(bot.commands.take_told(), [] as [String; 0]);
        assert_eq!(commands::take_refusals(), [] as [String; 0]);
        assert!(ok(&mut bot, "rlv\tstatus").contains("rlv: override"));
    }

    #[test]
    fn dialogs_wait_until_the_session_ends_and_the_history_outlives_it() {
        let mut bot = on_grid(full());
        hear(&mut bot, yes_or_no(5));
        hear(&mut bot, yes_or_no(6));
        ok(&mut bot, "dialog\tignore\t1");
        assert!(bot.commands.take_dialogs_changed());
        bot.drop_session();
        assert!(bot.commands.take_dialogs_changed());
        assert_eq!(command(&mut bot, "dialog\tlist"), Response::Ok(None));
        assert!(ok(&mut bot, "dialog\tlist\tall").starts_with("1\tignored\t"));
    }

    #[test]
    fn recvim_hides_a_message_and_rlv_answers_it() {
        let (mut bot, got) = recorded_by(rlv_on(), &["im:avatar"]);
        ok(&mut bot, "rlv\tcmd\t@recvim=n");
        hear(&mut bot, janes("are you there?"));
        assert_eq!(answers(&mut bot), [(jane_id(), RLV_RECVIM_REPLY.to_string())]);
        assert_eq!(
            recorded(&mut bot),
            [pair("im", "(blocked by RLV: recvim)"), pair("im_auto", RLV_RECVIM_REPLY)]
        );
        // Every blocked message is answered.
        hear(&mut bot, janes("hello?"));
        assert_eq!(answers(&mut bot), [(jane_id(), RLV_RECVIM_REPLY.to_string())]);
        // What `recvim` hides is no event for a handler, and neither is
        // the reply RLV viewers send in its place.
        assert_eq!(got.events(), []);
        recorded(&mut bot);
        ok(&mut bot, "rlv\tcmd\t@recvim=y");
        hear(&mut bot, janes("hi"));
        assert_eq!(answers(&mut bot), []);
        assert_eq!(recorded(&mut bot), [pair("im", "hi")]);
        assert_eq!(got.events().len(), 1);
    }

    #[test]
    fn recvim_answers_whether_autoreply_is_on_or_not() {
        let mut bot = on_grid(rlv_on());
        ok(&mut bot, &format!("rlv\tcmd\t@recvimfrom:{}=n", jane_id()));
        hear(&mut bot, janes("hi"));
        assert_eq!(answers(&mut bot), [(jane_id(), RLV_RECVIM_REPLY.to_string())]);
        hear(&mut bot, im_from(Uuid::from_bytes([0x2b; 16]), "John Roe", "hi"));
        assert_eq!(answers(&mut bot), []);
        let rule = format!("recvimfrom:{}", jane_id());
        assert_eq!(
            recorded(&mut bot),
            [
                pair("im", &format!("(blocked by RLV: {rule})")),
                pair("im_auto", RLV_RECVIM_REPLY),
                pair("im", "hi")
            ]
        );
    }

    // --------------------------------------------------------- handlers

    use crate::handler::testing::{recording, Recording};

    /// A bot on a simulator that takes everything, with one recording
    /// handler that wants the events of these names.
    fn recorded_by(config: Config, wants: &[&str]) -> (Bot, Recording) {
        let (handler, got) = recording("recorder", wants);
        let mut bot = bot_with(config, vec![handler]);
        bot.grid = Some(commands::testing::FakeGrid::default());
        (bot, got)
    }

    fn im_to_jane(text: &str) -> String {
        format!("im\t{}\t{text}", jane_id())
    }

    #[test]
    fn a_bot_without_handlers_refuses_the_commands_of_handlers() {
        let mut bot = bot_with(full(), Vec::new());
        let reason = refused(&mut bot, "handler\tlist");
        assert!(reason.contains("`handler`"), "{reason}");
        let reason = refused(&mut bot, "autoreply\tstatus");
        assert!(reason.contains("`autoreply`"), "{reason}");
        // An instant message is recorded, and nothing comes of it.
        bot.grid = Some(commands::testing::FakeGrid::default());
        hear(&mut bot, janes("hi"));
        assert_eq!(asked(&mut bot), []);
        assert_eq!(recorded(&mut bot), [pair("im", "hi")]);
    }

    #[test]
    fn a_handler_answers_its_own_commands_and_is_told_who_asked() {
        let (first, first_got) = recording("first", &[]);
        let (second, second_got) = recording("second", &[]);
        let mut bot = bot_with(rlv_on(), vec![first, second]);
        second_got.own("handler", Ok("from the second"));
        assert_eq!(ok(&mut bot, "handler\tlist"), "from the second");
        let list = Request::decode(b"handler\tlist").unwrap();
        assert_eq!(second_got.asked(), [(list.clone(), commands::Origin::Operator)]);
        // What a module asks by itself is told apart from the operator's.
        let (reply, answer) = mpsc::channel();
        bot.control_as(list.clone(), reply, true, Interface::Web, Instant::now());
        assert_eq!(answer.try_recv(), Ok(Response::Ok(Some("from the second".to_string()))));
        assert_eq!(second_got.asked(), [(list.clone(), commands::Origin::Page)]);
        // Never the exempt command of an override, which stays in place.
        ok(&mut bot, "rlv\tmode\toverride");
        ok(&mut bot, "handler\tlist");
        assert_eq!(second_got.asked(), [(list, commands::Origin::Operator)]);
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
        // The first of the list that answers is the one, a refusal too.
        first_got.own("handler", Err("not from the first"));
        assert_eq!(refused(&mut bot, "handler\tlist"), "not from the first");
        assert_eq!(first_got.asked().len(), 1);
        assert_eq!(second_got.asked(), []);
        // A command none of them answers is refused by its name.
        assert!(refused(&mut bot, "autoreply\tstatus").contains("`autoreply`"));
    }

    #[test]
    fn a_handler_is_handed_the_events_it_wants_and_no_other() {
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        ok(&mut bot, &im_to_jane("one moment"));
        assert_eq!(got.events(), []);
        hear(&mut bot, janes("hi"));
        let handed = got.events();
        let [events::Event::Im(im)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!(handed[0].name(), "im:avatar");
        assert_eq!(im.text, "hi");
        assert!(matches!(&im.sender, events::Sender::Avatar(jane) if jane.uuid == jane_id()));
        // What it wants may change while the bot runs.
        got.want(&["sent:im"]);
        hear(&mut bot, janes("hello?"));
        ok(&mut bot, &im_to_jane("back"));
        let handed = got.events();
        let [events::Event::SentIm(sent)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!(
            (sent.to.uuid, sent.text.as_str(), sent.by),
            (jane_id(), "back", events::SentBy::Operator)
        );
    }

    #[test]
    fn a_handlers_command_is_carried_out_as_its_own_and_answered() {
        let (mut bot, got) = recorded_by(full(), &["sent:im"]);
        assert!(!bot.service_handlers(Instant::now()));
        got.give(&im_to_jane("hello"));
        assert!(bot.service_handlers(Instant::now()));
        // As an action's: the message goes out as an automatic response.
        assert_eq!(answers(&mut bot), [(jane_id(), "hello".to_string())]);
        let answered = got.answers();
        assert!(matches!(&answered[..], [Response::Ok(_)]), "{answered:?}");
        // What it sent is an event for the handlers again, its own too.
        let handed = got.events();
        let [events::Event::SentIm(sent)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!((sent.auto, sent.by), (true, events::SentBy::Handler));
        // One command at a time, in the order they were given.
        got.give("say\tone");
        got.give("say\ttwo");
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), [said("one"), said("two")]);
        assert_eq!(got.answers().len(), 2);
    }

    #[test]
    fn a_handlers_refused_command_is_answered_with_the_reason_and_leaves_an_override() {
        let (mut bot, got) = recorded_by(rlv_on(), &[]);
        says(&mut bot, &collar(), "@sendim=n");
        got.give(&im_to_jane("hello"));
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), []);
        let answered = got.answers();
        assert!(
            matches!(&answered[..], [Response::Error(reason)] if reason.contains("sendim") && reason.contains("Collar")),
            "{answered:?}"
        );
        // An override is the operator's: the handler's command is held
        // to the restrictions all the same, and does not use it up.
        ok(&mut bot, "rlv\tmode\toverride");
        got.give(&im_to_jane("hello"));
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), []);
        assert!(matches!(&got.answers()[..], [Response::Error(_)]));
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
        // The operator's next command is the exempt one.
        ok(&mut bot, &im_to_jane("from the operator"));
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"));
    }

    #[test]
    fn a_handlers_movement_command_leaves_the_placement_mode() {
        // The mode is the placement handler's to keep: the bot tells it
        // whose a movement was. For its own part it gives a startup
        // script that still waits up only for one that is not a
        // handler's.
        let (handler, got) = recording("recorder", &["moved:stand"]);
        let config = Config {
            startup: script("say hello\n"),
            ..full()
        };
        let mut bot = bot_with(config, vec![handler]);
        bot.startup_head(Instant::now()).unwrap();
        bot.grid = Some(commands::testing::FakeGrid::default());
        got.give("stand");
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), [commands::testing::Call::Stand]);
        let answered = got.answers();
        assert!(matches!(&answered[..], [Response::Ok(_)]), "{answered:?}");
        let fired = moves(&got);
        assert_eq!((fired.len(), fired[0].by), (1, events::SentBy::Handler));
        assert!(bot.script.waiting());
        // The operator's next command moves nothing.
        command(&mut bot, "say\thello");
        assert!(bot.script.waiting());
        // The operator's own `stand` is what takes the avatar over.
        command(&mut bot, "stand");
        assert_eq!(moves(&got)[0].by, events::SentBy::Operator);
        assert!(script_is_over(&bot));
    }

    #[test]
    fn a_handlers_command_that_a_handler_answers_is_answered_to_the_one_that_gave_it() {
        let journal = handler::testing::Journal::default();
        let (giver, gave) = journal.handler("giver", &[]);
        let (keeper, got) = journal.handler("keeper", &[]);
        let mut bot = bot_with(rlv_on(), vec![giver, keeper]);
        bot.grid = Some(commands::testing::FakeGrid::default());
        got.own("home", Ok("placement: holding Target/128/128/25 stand"));
        let home = Request::decode(b"home").unwrap();
        // The handler that holds the placement answers, told that the
        // command is a handler's, and the answer goes to the giver.
        gave.give("home");
        assert!(bot.service_handlers(Instant::now()));
        let held = commands::Origin::Handler(Standing::Held);
        assert_eq!(got.asked(), [(home.clone(), held)]);
        assert_eq!(
            gave.answers(),
            [Response::Ok(Some("placement: holding Target/128/128/25 stand".to_string()))]
        );
        assert_eq!(asked(&mut bot), []);
        // An override stays in place for the operator's next command: the
        // handler's is never the exempt one.
        ok(&mut bot, "rlv\tmode\toverride");
        gave.give("home");
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(got.asked(), [(home.clone(), held)]);
        assert!(matches!(&gave.answers()[..], [Response::Ok(_)]));
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
        // A refusal is the answer the giver gets.
        let (giver, gave) = recording("giver", &[]);
        let (keeper, got) = recording("keeper", &[]);
        let mut bot = bot_with(rlv_on(), vec![giver, keeper]);
        got.own("home", Err("held back by RLV"));
        gave.give("home");
        bot.service_handlers(Instant::now());
        assert_eq!(gave.answers(), [Response::Error("held back by RLV".to_string())]);
        assert_eq!(got.asked().len(), 1);
        // A command no handler answers is carried out as before, and
        // none of them is asked about it.
        bot.grid = Some(commands::testing::FakeGrid::default());
        gave.give("say\thello");
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), [said("hello")]);
        assert!(matches!(&gave.answers()[..], [Response::Ok(_)]));
        assert_eq!(got.asked(), []);
    }

    #[test]
    fn a_handlers_command_that_no_handler_answers_is_refused_by_its_name() {
        let (mut bot, got) = recorded_by(full(), &[]);
        bot.grid = Some(commands::testing::FakeGrid::default());
        got.give("home");
        assert!(bot.service_handlers(Instant::now()));
        let answered = got.answers();
        assert!(
            matches!(&answered[..], [Response::Error(reason)] if reason.contains("`home`")),
            "{answered:?}"
        );
        assert_eq!(asked(&mut bot), []);
    }

    #[test]
    fn the_handler_that_answers_persist_and_home_is_told_the_exempt_command() {
        let (handler, got) = recording("keeper", &[]);
        let mut bot = bot_with(rlv_on(), vec![handler]);
        got.own("home", Ok("Target/128/128/25 stand"));
        got.own("persist", Err("the object is elsewhere"));
        let home = Request::decode(b"home").unwrap();
        // The operator's, as any command a handler answers.
        assert_eq!(ok(&mut bot, "home"), "Target/128/128/25 stand");
        assert_eq!(got.asked(), [(home.clone(), commands::Origin::Operator)]);
        // Under an override it is the exempt one, and uses it up.
        ok(&mut bot, "rlv\tmode\toverride");
        ok(&mut bot, "home");
        assert_eq!(got.asked(), [(home, commands::Origin::Exempt)]);
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"));
        // A refusal is the command's answer, and uses the override up too.
        ok(&mut bot, "rlv\tmode\toverride");
        assert_eq!(refused(&mut bot, "persist\tcur\tstand"), "the object is elsewhere");
        let persist = Request::decode(b"persist\tcur\tstand").unwrap();
        assert_eq!(got.asked(), [(persist, commands::Origin::Exempt)]);
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"));
        // An operator's persist that was carried out ends the wait of
        // an earlier `requesttp`; the handler's event of what is held
        // does so as well.
        bot.grid = Some(commands::testing::FakeGrid::default());
        ok(&mut bot, &format!("requesttp\t{}", jane_id()));
        ok(&mut bot, "home");
        hear(
            &mut bot,
            SessionEvent::TeleportOffer {
                from: jane_id(),
                name: "Jane Doe".to_string(),
                lure: Uuid::from_bytes([1; 16]),
                text: String::new(),
            },
        );
        assert_eq!(asked(&mut bot), [commands::testing::Call::RequestTp(jane_id(), String::new())]);
    }

    #[test]
    fn the_bot_keeps_what_a_placement_event_says_is_held() {
        let (handler, got) = recording("keeper", &[]);
        let mut bot = bot_with(full(), vec![handler]);
        // Until it is told, what the config describes, in holding mode.
        assert_eq!(bot.held(), &Placement::of_config(&full()));
        assert!(!bot.is_manual());
        let raise = |mode, location: Option<Location>, sit| {
            got.raise(events::Event::Placement(events::PlacementChange {
                time: 0,
                mode,
                location,
                sit,
            }));
        };
        raise(
            events::PlacementMode::Holding,
            Some(at("Blue Lagoon", 10.0, 20.0, 30.0)),
            SitState::Ground,
        );
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(bot.held().to_string(), "Blue Lagoon/10/20/30 ground");
        assert!(ok(&mut bot, "status").ends_with("persist: Blue Lagoon/10/20/30 ground\nmode: holding"));
        // A login asks for the held location.
        assert_eq!(bot.decide(Instant::now()), Decision::Login(login::Start::Target));
        // Manual mode: the held placement as it was, and a login at the
        // last location.
        raise(
            events::PlacementMode::Manual,
            Some(at("Blue Lagoon", 10.0, 20.0, 30.0)),
            SitState::Ground,
        );
        assert!(bot.service_handlers(Instant::now()));
        assert!(bot.is_manual());
        assert!(ok(&mut bot, "status").ends_with("persist: Blue Lagoon/10/20/30 ground\nmode: manual"));
        assert_eq!(bot.decide(Instant::now()), Decision::Login(login::Start::Last));
        // No location held: where the config's `start` says.
        raise(events::PlacementMode::Holding, None, SitState::Stand);
        assert!(bot.service_handlers(Instant::now()));
        assert!(ok(&mut bot, "status").ends_with("persist: unknown stand\nmode: holding"));
        assert_eq!(bot.decide(Instant::now()), Decision::Login(login::Start::Last));
    }

    #[test]
    fn a_bot_without_the_placement_logs_in_and_holds_nothing_by_itself() {
        let mut bot = bot_with(full(), Vec::new());
        bot.grid = Some(commands::testing::FakeGrid::default());
        // It logs in asking for the configured place.
        assert_eq!(bot.decide(Instant::now()), Decision::Login(login::Start::Target));
        assert_eq!(
            ok(&mut bot, "status"),
            format!("connected: no\navatar: Sit Bot\npersist: Target/128/128/25 {OBJECT}\nmode: holding")
        );
        // In another region, and not seated: it neither teleports nor
        // sits the avatar.
        hear(&mut bot, SessionEvent::RegionEntered("Home".to_string()));
        looks(&mut bot, Some(standing_at(128.0, 128.0, 25.0)));
        bot.service_handlers(Instant::now() + Duration::from_secs(3600));
        assert_eq!(asked(&mut bot), []);
        assert_eq!(bot.decide(Instant::now()), Decision::Wait(None));
        // `persist` and `home` are a handler's to answer.
        for line in ["persist\tcur\tstand", "persist", "home"] {
            let command = line.split('\t').next().unwrap_or_default();
            let reason = refused(&mut bot, line);
            assert!(reason.contains(&format!("`{command}`")), "{reason}");
        }
        // The session lost: it logs in again after the delay.
        hear(&mut bot, SessionEvent::Lost("kicked".to_string()));
        assert!(matches!(bot.decide(Instant::now()), Decision::Wait(Some(_))));
        let later = Instant::now() + Duration::from_secs(11);
        assert_eq!(bot.decide(later), Decision::Login(login::Start::Target));
    }

    #[test]
    fn what_a_handler_writes_goes_to_the_operator_log() {
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        got.write("recorder: one");
        got.write("recorder: two");
        // After the handler was handed an event.
        hear(&mut bot, janes("hi"));
        assert_eq!(bot.take_handler_lines(), ["recorder: one", "recorder: two"]);
        // And after it was asked for its next command.
        got.write("recorder: three");
        assert!(!bot.service_handlers(Instant::now()));
        assert_eq!(bot.take_handler_lines(), ["recorder: three"]);
        assert_eq!(bot.take_handler_lines(), [] as [String; 0]);
    }

    // ------------------------------------------------ the avatar's state

    /// Standing in `Blue Lagoon`, where the simulator reported it.
    fn standing_at(x: f32, y: f32, z: f32) -> Around {
        Around {
            here: at("Blue Lagoon", x, y, z),
            sitting: persist::Sitting::Standing,
            reported: Some([x, y, z]),
            placed: false,
            seat_name: "",
            learned: None,
        }
    }

    /// Seated on the bench at this place on it, the bench where it puts
    /// the avatar at 131, 64.5, 23 once the simulator has placed it.
    fn on_bench(placed: bool) -> Around {
        Around {
            here: at("Blue Lagoon", 131.0, 64.5, 23.0),
            sitting: persist::Sitting::Object(bench()),
            reported: Some([0.0, 0.5, 0.6]),
            placed,
            seat_name: "",
            learned: None,
        }
    }

    /// The `state` events the handler was handed since the last look.
    fn changes(got: &Recording) -> Vec<events::StateChange> {
        let state = |event| match event {
            events::Event::State(change) => change,
            other => panic!("{other:?}"),
        };
        got.events().into_iter().map(state).collect()
    }

    /// The one `state` event the handler was handed: as it is, as it was.
    fn change(got: &Recording) -> (Option<events::AvatarState>, Option<events::AvatarState>) {
        let mut changes = changes(got);
        assert_eq!(changes.len(), 1, "{changes:?}");
        let change = changes.remove(0);
        (change.state, change.old)
    }

    #[test]
    fn a_login_and_a_lost_session_are_changes_of_the_state() {
        let (mut bot, got) = recorded_by(full(), &["state"]);
        // Before the first login the avatar has no state, and had none.
        looks(&mut bot, None);
        assert_eq!(changes(&got), []);
        looks(&mut bot, Some(standing_at(128.0, 128.0, 25.0)));
        let (state, old) = change(&got);
        assert_eq!(old, None);
        let state = state.expect("a state");
        assert_eq!(state.region, "Blue Lagoon");
        assert_eq!(state.position, Some([128.0, 128.0, 25.0]));
        assert_eq!(state.raw, Some([128.0, 128.0, 25.0]));
        assert_eq!((state.sitting, &state.seat), (events::SitKind::None, &None));
        // The session is lost: the state it had is the old one.
        looks(&mut bot, None);
        let (now, old) = change(&got);
        assert_eq!(now, None);
        assert_eq!(old, Some(state));
        // Between sessions there is none, and nothing fires.
        looks(&mut bot, None);
        assert_eq!(changes(&got), []);
    }

    #[test]
    fn the_state_fires_once_for_what_changed_since_the_last_look() {
        let (mut bot, got) = recorded_by(full(), &["state"]);
        looks(&mut bot, Some(standing_at(128.0, 128.0, 25.0)));
        changes(&got);
        // Chat, and nothing about the avatar.
        hear(&mut bot, owner_say("hello"));
        looks(&mut bot, Some(standing_at(128.0, 128.0, 25.0)));
        assert_eq!(changes(&got), []);
        // The simulator reports the avatar somewhere else.
        looks(&mut bot, Some(standing_at(130.0, 128.0, 25.0)));
        let (state, old) = change(&got);
        assert_eq!(old.expect("the old state").position, Some([128.0, 128.0, 25.0]));
        assert_eq!(state.expect("a state").position, Some([130.0, 128.0, 25.0]));
        // Two reports before the bot looks again are one event, with the
        // later of them and the state of the last look.
        bot.world = Some(Box::new(standing_at(131.0, 128.0, 25.0)));
        looks(&mut bot, Some(standing_at(132.0, 128.0, 25.0)));
        let (state, old) = change(&got);
        assert_eq!(old.expect("the old state").position, Some([130.0, 128.0, 25.0]));
        assert_eq!(state.expect("a state").position, Some([132.0, 128.0, 25.0]));
        // A report that differs by a hair is a change: there is no
        // threshold.
        looks(&mut bot, Some(standing_at(132.0, 128.0, 25.000_002)));
        assert_eq!(changes(&got).len(), 1);
        // A teleport outdates what the simulator reported.
        let mut arrived = standing_at(40.0, 50.0, 22.0);
        arrived.reported = None;
        looks(&mut bot, Some(arrived));
        let (state, _) = change(&got);
        let state = state.expect("a state");
        assert_eq!((state.position, state.raw), (Some([40.0, 50.0, 22.0]), None));
    }

    #[test]
    fn sitting_down_and_being_carried_change_the_state() {
        let (mut bot, got) = recorded_by(full(), &["state"]);
        looks(&mut bot, Some(standing_at(100.0, 100.0, 25.0)));
        changes(&got);
        // The sit is confirmed before the simulator has placed the seat.
        looks(&mut bot, Some(on_bench(false)));
        let (state, old) = change(&got);
        assert_eq!(old.expect("the old state").sitting, events::SitKind::None);
        let state = state.expect("a state");
        assert_eq!(state.sitting, events::SitKind::Object);
        assert_eq!((state.position, state.raw), (None, Some([0.0, 0.5, 0.6])));
        let seat = state.seat.expect("a seat");
        assert_eq!((seat.uuid, seat.name.as_str()), (Some(bench()), ""));
        // The seat is placed, and then named.
        looks(&mut bot, Some(on_bench(true)));
        let (state, _) = change(&got);
        assert_eq!(state.expect("a state").position, Some([131.0, 64.5, 23.0]));
        let mut named = on_bench(true);
        named.seat_name = "Bench";
        looks(&mut bot, Some(named.clone()));
        let (state, old) = change(&got);
        assert_eq!(old.and_then(|old| old.seat).map(|seat| seat.name), Some(String::new()));
        assert_eq!(state.and_then(|state| state.seat).map(|seat| seat.name), Some("Bench".to_string()));
        // The seat moves and the avatar's place on it stays.
        let mut carried = named;
        carried.here = at("Blue Lagoon", 141.0, 64.5, 23.0);
        looks(&mut bot, Some(carried));
        let (state, old) = change(&got);
        let (state, old) = (state.expect("a state"), old.expect("the old state"));
        assert_ne!(state.position, old.position);
        assert_eq!(state.raw, old.raw);
        // A seat the simulator has not named, and the ground.
        let mut attached = on_bench(false);
        attached.sitting = persist::Sitting::Unnamed;
        looks(&mut bot, Some(attached));
        let (state, _) = change(&got);
        let state = state.expect("a state");
        assert_eq!(state.sitting, events::SitKind::Object);
        assert_eq!(state.seat.expect("a seat").uuid, None);
        let mut ground = standing_at(100.0, 100.0, 25.0);
        ground.sitting = persist::Sitting::Ground;
        looks(&mut bot, Some(ground));
        let (state, _) = change(&got);
        let state = state.expect("a state");
        assert_eq!((state.sitting, state.seat), (events::SitKind::Ground, None));
    }

    #[test]
    fn the_state_fires_whoever_changed_it() {
        let (mut bot, got) = recorded_by(full(), &["state"]);
        looks(&mut bot, Some(on_bench(true)));
        changes(&got);
        // The operator's command, and the simulator's report of it.
        command(&mut bot, "stand");
        assert_eq!(asked(&mut bot), [commands::testing::Call::Stand]);
        looks(&mut bot, Some(standing_at(132.0, 65.0, 23.5)));
        let (state, old) = change(&got);
        assert_eq!(old.expect("the old state").sitting, events::SitKind::Object);
        assert_eq!(state.expect("a state").sitting, events::SitKind::None);
        // A handler's command: the handler that gave it is handed the
        // event like any other that wants it.
        looks(&mut bot, Some(on_bench(true)));
        changes(&got);
        got.give("stand");
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), [commands::testing::Call::Stand]);
        looks(&mut bot, Some(standing_at(132.0, 65.0, 23.5)));
        let (state, _) = change(&got);
        assert_eq!(state.expect("a state").sitting, events::SitKind::None);
    }

    #[test]
    fn a_state_event_goes_to_the_handlers_in_their_order_and_they_act_on_it() {
        let journal = crate::handler::testing::Journal::default();
        let (first, first_got) = journal.handler("first", &["state"]);
        let (second, second_got) = journal.handler("second", &["state"]);
        let (third, third_got) = journal.handler("third", &["im:avatar"]);
        let mut bot = bot_with(full(), vec![first, second, third]);
        bot.grid = Some(commands::testing::FakeGrid::default());
        // What a handler gives when it is handed the event is carried
        // out in the same pass, and what it writes is logged.
        second_got.give("say\tarrived");
        second_got.write("second: saw the avatar arrive");
        looks(&mut bot, Some(standing_at(128.0, 128.0, 25.0)));
        assert_eq!(journal.take(), ["first: state", "second: state"]);
        assert_eq!(changes(&first_got).len(), 1);
        assert_eq!(third_got.events(), []);
        assert_eq!(asked(&mut bot), [said("arrived")]);
        assert_eq!(second_got.answers().len(), 1);
        assert_eq!(bot.take_handler_lines(), ["second: saw the avatar arrive"]);
    }

    // ------------------------------------ what a handler can ask the bot

    #[test]
    fn a_handler_reads_the_avatars_state_from_the_bot_without_an_event() {
        let (handler, got) = recording("recorder", &[]);
        let mut bot = bot_with(full(), vec![handler]);
        got.own("handler", Ok("mine"));
        got.own("persist", Ok("held"));
        got.watch(&[], &[bench(), object()]);
        // No session: the avatar has no state.
        ok(&mut bot, "persist\tcur\tcur");
        let seen = got.seen();
        assert_eq!((seen.state, seen.follows), (None, false));
        assert_eq!(seen.regions, [None, None]);
        // Seated on a prim: its region, its position and its seat, though
        // no event was fired for it.
        let mut around = on_bench(true);
        around.learned = Some(bench());
        bot.world = Some(Box::new(around));
        ok(&mut bot, "persist\tcur\tcur");
        let seen = got.seen();
        let state = seen.state.expect("a state");
        assert_eq!(
            (state.region.as_str(), state.position, state.sitting),
            ("Blue Lagoon", Some([131.0, 64.5, 23.0]), events::SitKind::Object)
        );
        assert_eq!(state.seat.and_then(|seat| seat.uuid), Some(bench()));
        assert_eq!(got.events(), []);
        // The region an object is known to be in: the one it was learned in.
        assert_eq!(seen.regions, [Some("Blue Lagoon".to_string()), None]);
        // Whether forced movements are followed is the RLV persist setting.
        ok(&mut bot, "rlv\tpersist\tfollow");
        ok(&mut bot, "handler\tlist");
        assert!(got.seen().follows);
        // The same when it is handed an event and asked for its next step.
        got.want(&["im:avatar"]);
        hear(&mut bot, janes("hi"));
        assert!(got.seen().state.is_some());
        bot.world = None;
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().state, None);
    }

    fn described(distance: f32) -> session::Thing {
        session::Thing {
            placement: session::Placement::InWorld,
            prims: vec![bench()],
            distance: Some(distance),
        }
    }

    #[test]
    fn the_bot_says_what_rlv_makes_of_a_step_before_it_is_given() {
        use handler::{Step, Verdict};
        let (mut bot, got) = recorded_by(rlv_on(), &[]);
        let steps = [
            Step::Teleport(at("Target", 128.0, 128.0, 25.0)),
            Step::Sit(bench()),
            Step::SitGround,
            Step::Stand,
        ];
        got.watch(&steps.map(|step| (step, Standing::Held)), &[]);
        let verdicts = |bot: &mut Bot| {
            bot.service_handlers(Instant::now());
            got.seen().verdicts
        };
        // Nothing holds anything.
        assert_eq!(verdicts(&mut bot), [Verdict::Go, Verdict::Go, Verdict::Go, Verdict::Go]);
        // Held back: the restriction and who holds it.
        says(&mut bot, &collar(), "@tploc=n");
        let said = verdicts(&mut bot);
        assert!(
            matches!(&said[0], Verdict::HeldBack { why, look: false } if why.contains("tploc") && why.contains("Collar")),
            "{said:?}"
        );
        assert_eq!(said[1..], [Verdict::Go, Verdict::Go, Verdict::Go]);
        // Let through: the persist override setting names its sort.
        ok(&mut bot, "rlv\tpersist\toverride\ttp");
        let said = verdicts(&mut bot);
        assert!(
            matches!(&said[0], Verdict::LetThrough(why) if why.contains("tploc") && why.contains("Collar")),
            "{said:?}"
        );
        ok(&mut bot, "rlv\tpersist\toverride\tnone");
        // Not described: held back only for want of the object's distance.
        says(&mut bot, &collar(), "@tploc=y,sittp:20=n");
        let said = verdicts(&mut bot);
        assert!(
            matches!(&said[1], Verdict::HeldBack { why, look: true } if why.contains("sittp")),
            "{said:?}"
        );
        // Described within reach, and out of it.
        bot.grid_mut().things.push((bench(), described(5.0)));
        assert_eq!(verdicts(&mut bot)[1], Verdict::Go);
        bot.grid_mut().things[0].1.distance = Some(30.0);
        let said = verdicts(&mut bot);
        assert!(matches!(&said[1], Verdict::HeldBack { look: false, .. }), "{said:?}");
        // A stand, and a sit on the ground, off an object `unsit` holds
        // the avatar on.
        says(&mut bot, &collar(), "@sittp:20=y,unsit=n");
        bot.grid_mut().sitting = Sitting::Object;
        let said = verdicts(&mut bot);
        assert!(
            matches!(&said[2], Verdict::HeldBack { why, .. } if why.contains("unsit")),
            "{said:?}"
        );
        assert!(
            matches!(&said[3], Verdict::HeldBack { why, .. } if why.contains("unsit")),
            "{said:?}"
        );
        ok(&mut bot, "rlv\tpersist\toverride\tsit");
        let said = verdicts(&mut bot);
        assert!(matches!(&said[3], Verdict::LetThrough(why) if why.contains("unsit")), "{said:?}");
        // A step that is to be given as one no restriction holds, or as
        // one held by all but the holder's, is asked about as that.
        ok(&mut bot, "rlv\tpersist\toverride\tnone");
        got.watch(
            &[
                (Step::Stand, Standing::Exempt),
                (Step::Stand, Standing::ExemptFrom(Who::Object(collar().id))),
                (Step::Stand, Standing::ExemptFrom(Who::Operator)),
            ],
            &[],
        );
        let said = verdicts(&mut bot);
        assert_eq!(said[..2], [Verdict::Go, Verdict::Go]);
        assert!(matches!(&said[2], Verdict::HeldBack { .. }), "{said:?}");
        // Between logins nothing can hold a step.
        let (handler, got) = recording("recorder", &[]);
        let mut bot = bot_with(rlv_on(), vec![handler]);
        says(&mut bot, &collar(), "@tploc=n");
        got.watch(&[(Step::Teleport(at("Target", 128.0, 128.0, 25.0)), Standing::Held)], &[]);
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().verdicts, [Verdict::Go]);
    }

    // -------------------------------- commands restrictions do not hold

    const TP_HOME: &str = "tp\t128\t128\t25\tHome";

    #[test]
    fn a_handlers_command_is_held_to_the_restrictions_as_its_standing_says() {
        use commands::testing::Call;
        let (mut bot, got) = recorded_by(rlv_on(), &[]);
        says(&mut bot, &collar(), "@tploc=n");
        // Held by default.
        got.give(TP_HOME);
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), []);
        let answered = got.answers();
        assert!(
            matches!(&answered[..], [Response::Error(reason)] if reason.contains("tploc")),
            "{answered:?}"
        );
        // Exempt: no restriction holds it.
        ok(&mut bot, "rlv\tmode\toverride");
        got.give_as(TP_HOME, Standing::Exempt);
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), [Call::Teleport("Home".to_string(), [128.0, 128.0, 25.0])]);
        // It is the handler's all the same: the override is still there
        // for the operator's next command.
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
        // All but one sender's: the bench's own `sittp` does not hold the
        // sit, the collar's `sit` does.
        let (mut bot, got) = recorded_by(rlv_on(), &[]);
        let sit = format!("sit\t{}", bench());
        let all_but_the_cage = Standing::ExemptFrom(Who::Object(cage().id));
        says(&mut bot, &cage(), "@sittp=n");
        got.give(&sit);
        assert!(bot.service_handlers(Instant::now()));
        // Held to it, the sit waits for the bench to be described.
        assert_eq!(asked(&mut bot), [Call::LookFor(bench())]);
        got.give_as(&sit, all_but_the_cage);
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
        let (mut bot, got) = recorded_by(rlv_on(), &[]);
        says(&mut bot, &cage(), "@sittp=n");
        says(&mut bot, &collar(), "@sit=n");
        got.give_as(&sit, all_but_the_cage);
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), []);
        let answered = got.answers();
        assert!(
            matches!(&answered[..], [Response::Error(reason)] if reason.contains("sit, held by") && reason.contains("Collar")),
            "{answered:?}"
        );
    }

    // -------------------------------------- events a handler raises

    #[test]
    fn an_event_a_handler_raises_goes_to_every_handler_that_wants_it() {
        let journal = crate::handler::testing::Journal::default();
        let (first, first_got) = journal.handler("first", &["im:avatar"]);
        let (second, second_got) = journal.handler("second", &["im:avatar", "sent:im"]);
        let (third, third_got) = journal.handler("third", &["sent:im"]);
        let mut bot = bot_with(full(), vec![first, second, third]);
        bot.grid = Some(commands::testing::FakeGrid::default());
        // Two, one after the other: in that order, to every handler
        // that wants them, the one that raised them among them.
        second_got.raise(events::testing::janes("one"));
        second_got.raise(events::testing::sent_to_jane("two", false, events::SentBy::Handler));
        // What a handler does about a raised event is carried out too.
        third_got.give("say\theard");
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(
            journal.take(),
            ["first: im:avatar", "second: im:avatar", "second: sent:im", "third: sent:im"]
        );
        assert_eq!(first_got.events(), [events::testing::janes("one")]);
        assert_eq!(second_got.events().len(), 2);
        assert_eq!(asked(&mut bot), [said("heard")]);
        // Nothing is left to do.
        assert!(!bot.service_handlers(Instant::now()));
    }

    #[test]
    fn a_handler_has_the_bot_look_for_an_object() {
        use handler::{Step, Verdict};
        let (mut bot, got) = recorded_by(rlv_on(), &[]);
        says(&mut bot, &collar(), "@sittp:20=n");
        got.watch(&[(Step::Sit(bench()), Standing::Held)], &[]);
        got.look_for(bench());
        assert!(bot.service_handlers(Instant::now()));
        assert_eq!(asked(&mut bot), [commands::testing::Call::LookFor(bench())]);
        assert!(matches!(&got.seen().verdicts[..], [Verdict::HeldBack { look: true, .. }]));
        // The simulator describes it: the next question about the sit is
        // answered with its distance.
        bot.grid_mut().things.push((bench(), described(5.0)));
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().verdicts, [Verdict::Go]);
        // Between logins there is nothing to look in.
        let (handler, got) = recording("recorder", &[]);
        let mut bot = bot_with(rlv_on(), vec![handler]);
        got.look_for(bench());
        assert!(bot.service_handlers(Instant::now()));
    }

    // ------------------------------------------ asking a handler again

    #[test]
    fn a_handler_is_asked_again_no_later_than_it_says() {
        let (mut bot, got) = recorded_by(full(), &[]);
        let now = Instant::now();
        assert_eq!(bot.next_deadline(), None);
        let in_ten = now + Duration::from_secs(10);
        got.ask_again(Some(in_ten));
        // The main loop wakes no later than then, and asks every handler
        // in every pass.
        assert_eq!(bot.next_deadline(), Some(in_ten));
        got.nexts();
        bot.service_handlers(in_ten);
        assert_eq!(got.nexts(), 1);
        got.ask_again(None);
        assert_eq!(bot.next_deadline(), None);
    }

    #[test]
    fn every_handler_is_asked_before_the_first_login() {
        let journal = crate::handler::testing::Journal::default();
        let (first, _first_got) = journal.handler("first", &["im:avatar"]);
        let (second, second_got) = journal.handler("second", &[]);
        let mut bot = bot_with(full(), vec![first, second]);
        // What a handler raises the first time it is asked has been
        // handed on by the time the bot decides to log in.
        second_got.raise(events::testing::janes("ready"));
        let decision = bot.decide(Instant::now());
        assert_eq!(journal.take(), ["first: im:avatar"]);
        assert_eq!(second_got.nexts(), 2);
        assert_eq!(decision, Decision::Login(login::Start::Target));
    }

    // ------------------------------------------ the events of a movement

    /// The `moved` events the handler was handed since the last look.
    fn moves(got: &Recording) -> Vec<events::Moved> {
        let moved = |event| match event {
            events::Event::Moved(moved) => Some(moved),
            _ => None,
        };
        got.events().into_iter().filter_map(moved).collect()
    }

    /// The names of the events the handler was handed since the last look.
    fn names(got: &Recording) -> Vec<&'static str> {
        got.events().iter().map(events::Event::name).collect()
    }

    const MOVEMENTS: [&str; 5] = ["moved:tp", "moved:sit", "moved:stand", "teleport:arrived", "teleport:failed"];

    #[test]
    fn a_movement_command_handed_to_the_simulator_fires_one_event() {
        use events::{MoveKind, SentBy};
        let (mut bot, got) = recorded_by(full(), &MOVEMENTS);
        // The operator's teleport: where it goes, with the region and the
        // height it resolved to.
        let _answer = send(&mut bot, "tp\t100\t120\t30\tHome");
        let fired = moves(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!((fired[0].kind, fired[0].by), (MoveKind::Tp, SentBy::Operator));
        assert_eq!(fired[0].to, Some(at("Home", 100.0, 120.0, 30.0)));
        assert_eq!((&fired[0].handler, fired[0].sender, fired[0].object), (&None, None, None));
        let _answer = send(&mut bot, "tp\t10\t10");
        assert_eq!(moves(&got)[0].to, Some(at("Home", 10.0, 10.0, 30.0)));
        // A sit: the object, and none for the ground.
        let _answer = send(&mut bot, &format!("sit\t{}", bench()));
        let fired = moves(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!(
            (fired[0].kind, fired[0].object, &fired[0].to),
            (MoveKind::Sit, Some(bench()), &None)
        );
        command(&mut bot, "sit\tground");
        let fired = moves(&got);
        assert_eq!((fired.len(), fired[0].kind, fired[0].object), (1, MoveKind::Sit, None));
        command(&mut bot, "stand");
        let fired = moves(&got);
        assert_eq!((fired.len(), fired[0].kind, fired[0].by), (1, MoveKind::Stand, SentBy::Operator));
        // An accepted teleport offer: a teleport without a destination.
        hear(&mut bot, janes_offer(1));
        assert_eq!(moves(&got), []);
        let _answer = send(&mut bot, "accept\ttp");
        let fired = moves(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!((fired[0].kind, fired[0].by, &fired[0].to), (MoveKind::Tp, SentBy::Operator, &None));
        // Asking for a teleport puts the avatar on its way as well.
        ok(&mut bot, &format!("requesttp\t{}", jane_id()));
        let fired = moves(&got);
        assert_eq!((fired.len(), fired[0].kind, &fired[0].to), (1, MoveKind::Tp, &None));
        // What moves nothing fires nothing.
        command(&mut bot, "say\thello");
        ok(&mut bot, "status");
        assert_eq!(names(&got), [] as [&str; 0]);
    }

    #[test]
    fn a_requesttp_fires_the_event_and_the_offer_that_answers_it_none() {
        use events::{MoveKind, SentBy};
        let (mut bot, got) = recorded_by(full(), &MOVEMENTS);
        // Nothing moves yet, but the avatar is on its way.
        ok(&mut bot, &format!("requesttp\t{}", jane_id()));
        let fired = moves(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!((fired[0].kind, fired[0].by, &fired[0].to), (MoveKind::Tp, SentBy::Operator, &None));
        // The offer that answers it is accepted by the bot itself; the
        // request's event stands for that teleport.
        let offered = bot.with_grid(|commands, grid| {
            commands.teleport_offer(jane_id(), "Jane Doe", Uuid::from_bytes([2; 16]), "", Some(grid), Instant::now());
        });
        assert!(offered.is_some());
        assert_eq!(
            asked(&mut bot).last(),
            Some(&commands::testing::Call::AcceptTp(Uuid::from_bytes([2; 16])))
        );
        bot.take_moves(Instant::now());
        assert_eq!(moves(&got), []);
    }

    #[test]
    fn a_refused_movement_fires_no_event() {
        let (handler, got) = recording("recorder", &MOVEMENTS);
        let mut bot = among_others(&["unsit"]);
        bot.handlers = Set::new(vec![handler]);
        bot.grid_mut().sitting = Sitting::Object;
        assert!(refused(&mut bot, "stand").contains("unsit"));
        assert!(refused(&mut bot, "sit\tchair").contains("chair"));
        assert_eq!(names(&got), [] as [&str; 0]);
        // Nor does one between logins.
        let (mut bot, got) = recorded_by(full(), &MOVEMENTS);
        bot.grid_mut().offline = true;
        refused(&mut bot, "stand");
        refused(&mut bot, "tp\t128\t128\t25\tHome");
        assert_eq!(names(&got), [] as [&str; 0]);
    }

    #[test]
    fn a_movement_event_says_whose_command_it_was() {
        use events::{MoveKind, SentBy};
        let (mut bot, got) = recorded_by(rlv_on(), &MOVEMENTS);
        // A forced RLV command: `rlv`, naming the object that sent it.
        says(&mut bot, &collar(), "@unsit=force");
        let fired = moves(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!((fired[0].kind, fired[0].by), (MoveKind::Stand, SentBy::Rlv));
        assert_eq!((fired[0].sender, &fired[0].handler), (Some(Who::Object(collar().id)), &None));
        // The operator's own through `rlv cmd` is the operator as a sender.
        ok(&mut bot, "rlv\tcmd\t@sitground=force");
        let fired = moves(&got);
        assert_eq!(
            (fired[0].kind, fired[0].by, fired[0].sender),
            (MoveKind::Sit, SentBy::Rlv, Some(Who::Operator))
        );
        // A forced teleport by region and by a place on the map.
        says(&mut bot, &collar(), "@tpto:Home/100/120/30=force");
        let fired = moves(&got);
        assert_eq!((fired[0].kind, fired[0].by), (MoveKind::Tp, SentBy::Rlv));
        assert_eq!(fired[0].to, Some(at("Home", 100.0, 120.0, 30.0)));
        says(&mut bot, &collar(), "@tpto:256100/256120/30=force");
        let fired = moves(&got);
        assert_eq!(
            (fired.len(), fired[0].kind, fired[0].by, &fired[0].to),
            (1, MoveKind::Tp, SentBy::Rlv, &None)
        );
        // A handler's own: `handler`, naming the handler.
        got.give(&format!("sit\t{}", bench()));
        assert!(bot.service_handlers(Instant::now()));
        let fired = moves(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!(
            (fired[0].kind, fired[0].by, fired[0].object),
            (MoveKind::Sit, SentBy::Handler, Some(bench()))
        );
        assert_eq!((fired[0].handler.as_deref(), fired[0].sender), (Some("recorder"), None));
        // The operator through a module: the operator.
        let (reply, _answer) = mpsc::channel();
        bot.control_as(Request::Stand, reply, false, Interface::Xmpp, Instant::now());
        let fired = moves(&got);
        assert_eq!((fired.len(), fired[0].kind, fired[0].by), (1, MoveKind::Stand, SentBy::Operator));
        // What the bot does by itself: an offer accepted for RLV.
        let collar_id = Who::Object(collar().id);
        bot.grid_mut().kept.set(collar_id, "Collar", "accepttp", None);
        let moved = bot.with_grid(|commands, grid| {
            commands.teleport_offer(
                Uuid::from_bytes([2; 16]),
                "Jane Doe",
                Uuid::from_bytes([1; 16]),
                "",
                Some(grid),
                Instant::now(),
            );
        });
        assert!(moved.is_some());
        bot.take_moves(Instant::now());
        let fired = moves(&got);
        assert_eq!(
            (fired.len(), fired[0].kind, fired[0].by, &fired[0].to),
            (1, MoveKind::Tp, SentBy::Bot, &None)
        );
    }

    #[test]
    fn how_a_teleport_ended_is_an_event() {
        let (mut bot, got) = recorded_by(full(), &MOVEMENTS);
        // Inside the region: it arrived.
        let _answer = send(&mut bot, "tp\t10\t10\t25");
        hear(&mut bot, SessionEvent::TeleportArrived);
        let handed = got.events();
        assert_eq!(
            handed.iter().map(events::Event::name).collect::<Vec<_>>(),
            ["moved:tp", "teleport:arrived"]
        );
        assert!(matches!(&handed[1], events::Event::Teleport(ended) if ended.failed.is_none()));
        // A region the grid does not have: it failed, after it was begun.
        let _answer = send(&mut bot, "tp\t128\t128\t25\tNowhere");
        hear(&mut bot, SessionEvent::TeleportFailed("region \"Nowhere\" not found".to_string()));
        let handed = got.events();
        assert_eq!(
            handed.iter().map(events::Event::name).collect::<Vec<_>>(),
            ["moved:tp", "teleport:failed"]
        );
        assert!(matches!(&handed[1], events::Event::Teleport(ended) if ended.failed.as_deref() == Some("region \"Nowhere\" not found")));
        // Whoever asked for it: one nobody here did fires too.
        hear(&mut bot, SessionEvent::TeleportFailed("timed out".to_string()));
        assert_eq!(names(&got), ["teleport:failed"]);
        // An arrival in another region shows as the avatar's state.
        got.want(&["state", "teleport:arrived", "teleport:failed"]);
        looks(&mut bot, Some(standing_at(128.0, 128.0, 25.0)));
        got.events();
        hear(&mut bot, SessionEvent::RegionEntered("Home".to_string()));
        let mut home = standing_at(128.0, 128.0, 25.0);
        home.here.region = "Home".to_string();
        looks(&mut bot, Some(home));
        let handed = got.events();
        let [events::Event::State(change)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!(change.state.as_ref().map(|state| state.region.as_str()), Some("Home"));
    }

    #[test]
    fn a_handover_between_simulators_is_no_change_of_the_state() {
        let here = Some(events::avatar_state(
            "Target",
            Some([128.0, 128.0, 25.0]),
            None,
            false,
            persist::Sitting::Standing,
            "",
        ));
        // On the way to another region the session names none: the
        // avatar keeps the state it had until it has arrived.
        assert!(between_simulators(&None, &here, true));
        // A session that has ended, a login that has not arrived, and an
        // arrival are what they are.
        assert!(!between_simulators(&None, &here, false));
        assert!(!between_simulators(&None, &None, true));
        assert!(!between_simulators(&here, &None, true));
        assert!(!between_simulators(&here, &here, true));
    }

    #[test]
    fn after_a_teleport_inside_the_region_the_avatar_stands_where_it_arrived() {
        use persist::Sitting;
        let seat = Sitting::Object(bench());
        // Arrived, and the simulator has not reported the avatar since:
        // the session still has it on the seat it left.
        assert_eq!(after_landing(true, None, seat, false), (Sitting::Standing, true));
        // Reported again: what the session says.
        assert_eq!(after_landing(true, Some([0.0, 0.5, 0.6]), seat, true), (seat, true));
        assert_eq!(
            after_landing(true, Some([10.0, 10.0, 25.0]), Sitting::Standing, false),
            (Sitting::Standing, false)
        );
        // No teleport: a new seat that has not been placed yet.
        assert_eq!(after_landing(false, None, seat, false), (seat, false));
    }

    // ------------------------------------------------ permission requests

    fn holder(config: Config) -> Bot {
        bot(config)
    }

    fn janes_offer(byte: u8) -> SessionEvent {
        SessionEvent::TeleportOffer {
            from: Uuid::from_bytes([2; 16]),
            name: "Jane Doe".to_string(),
            lure: Uuid::from_bytes([byte; 16]),
            text: String::new(),
        }
    }

    // ------------------------------------------------- request events

    const REQUESTS: [&str; 7] = [
        "request:tp",
        "request:tprequest",
        "request:friend",
        "request:inventory",
        "request:group",
        "request:script",
        "request:experience",
    ];

    fn jane2() -> Uuid {
        Uuid::from_bytes([2; 16])
    }

    fn ball() -> Uuid {
        Uuid::from_bytes([0xBA; 16])
    }

    /// The script in the dance ball asks for these permissions, for this
    /// experience if one is named.
    fn ball_asks(permissions: i32, experience: Option<Uuid>) -> SessionEvent {
        SessionEvent::PermissionRequest {
            object: ball(),
            item: Uuid::from_bytes([0xB5; 16]),
            object_name: "Dance Ball".to_string(),
            owner_name: "Jane Doe".to_string(),
            permissions,
            experience,
        }
    }

    /// The simulator says Jane Doe owns the dance ball.
    fn ball_is_janes() -> SessionEvent {
        SessionEvent::ObjectOwner {
            object: ball(),
            owner: jane2(),
            group: Uuid::nil(),
            name: None,
        }
    }

    fn notecard_from_jane(byte: u8) -> SessionEvent {
        SessionEvent::InventoryOffer(session::InventoryOffer {
            from: jane2(),
            name: "Jane Doe".to_string(),
            from_group: false,
            from_object: false,
            transaction: Uuid::from_bytes([byte; 16]),
            asset_type: inventory::ASSET_NOTECARD,
            text: "Rules".to_string(),
            item: None,
        })
    }

    /// The collar holds this restriction on the stand-in.
    fn collar_holds(bot: &mut Bot, behaviour: &str) {
        let collar = rlv::Who::Object(Uuid::from_bytes([0xC0; 16]));
        bot.grid_mut().kept.set(collar, "Collar", behaviour, None);
    }

    /// The `request` events the handler was handed since the last look.
    fn requests(got: &Recording) -> Vec<events::Request> {
        let request = |event| match event {
            events::Event::Request(request) => Some(request),
            _ => None,
        };
        got.events().into_iter().filter_map(request).collect()
    }

    #[test]
    fn a_teleport_offer_fires_one_request_event_and_then_its_line_is_written() {
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        hear(&mut bot, janes_offer(1));
        let handed = got.events();
        assert_eq!(handed.iter().map(events::Event::name).collect::<Vec<_>>(), ["request:tp"]);
        let events::Event::Request(request) = &handed[0] else {
            panic!("{handed:?}")
        };
        assert_eq!((request.number, request.kinds.as_slice()), (1, [perms::Kind::Tp].as_slice()));
        assert!(matches!(&request.sender, Some(events::Sender::Avatar(avatar)) if avatar.uuid == jane2()));
        // No handler took it: it waits, and the log says so.
        assert_eq!(
            bot.commands.take_told(),
            [format!(
                "teleport offer from Jane Doe <{}>: waits; `rslbot ctl accept tp` accepts it",
                jane2()
            )]
        );
        assert_eq!(ok(&mut bot, "perms\twaiting").lines().count(), 1);
        // Nothing fires for it again.
        bot.take_arrivals(Instant::now());
        assert_eq!(requests(&got), []);
        // A handler that is not made for it is not handed it.
        got.want(&["request:script"]);
        hear(&mut bot, janes_offer(2));
        assert_eq!(requests(&got), []);
    }

    #[test]
    fn a_request_event_fires_after_the_lookups_and_not_when_the_request_arrived() {
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        let now = Instant::now();
        hear_at(&mut bot, ball_asks(0x10, None), now);
        assert_eq!(asked(&mut bot), [commands::testing::Call::OwnerOf(ball())]);
        assert_eq!(requests(&got), []);
        // The simulator says who owns the object two seconds later.
        hear_at(&mut bot, ball_is_janes(), now + Duration::from_secs(2));
        let fired = requests(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!(events::Event::Request(fired[0].clone()).name(), "request:script");
        let Some(events::Sender::Object(object)) = &fired[0].sender else {
            panic!("{:?}", fired[0].sender)
        };
        assert!(matches!(&object.owner, Some(events::Owner::Avatar(owner)) if owner.uuid == jane2()));
        assert_eq!(object.claimed_owner, None);
        // One the simulator does not answer in time fires when the time
        // is up, with the owner as the request claimed it.
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        hear_at(&mut bot, ball_asks(0x10, None), now);
        testing::requests_due(&mut bot, now + commands::LOOKUP_LIMIT - Duration::from_millis(1));
        assert_eq!(requests(&got), []);
        testing::requests_due(&mut bot, now + commands::LOOKUP_LIMIT);
        let fired = requests(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        let Some(events::Sender::Object(object)) = &fired[0].sender else {
            panic!("{:?}", fired[0].sender)
        };
        assert_eq!((&object.owner, object.claimed_owner.as_deref()), (&None, Some("Jane Doe")));
    }

    #[test]
    fn an_experience_request_fires_its_own_event_and_no_script_event() {
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        let realms = Uuid::from_bytes([0xE1; 16]);
        hear(&mut bot, ball_asks(0x1034, Some(realms)));
        hear(&mut bot, ball_is_janes());
        assert_eq!(requests(&got), [], "the grid has not named the experience");
        testing::experience_named(&mut bot, realms, Some("Linden Realms"));
        let handed = got.events();
        assert_eq!(handed.iter().map(events::Event::name).collect::<Vec<_>>(), ["request:experience"]);
        let events::Event::Request(request) = &handed[0] else {
            panic!("{handed:?}")
        };
        assert!(
            matches!(&request.asked, events::Asked::Experience { experience } if experience.uuid == realms && experience.name.as_deref() == Some("Linden Realms"))
        );
        assert_eq!(request.kinds, [perms::Kind::Experience]);
    }

    #[test]
    fn a_request_rlv_has_the_bot_drop_or_accept_fires_no_event() {
        // Dropped for RLV.
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        collar_holds(&mut bot, "tplure");
        hear(&mut bot, janes_offer(1));
        assert_eq!(requests(&got), []);
        assert_eq!(command(&mut bot, "perms\twaiting"), Response::Ok(None));
        // Accepted for RLV: the bot grants it.
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        collar_holds(&mut bot, "acceptpermission");
        hear(&mut bot, ball_asks(0x4, None));
        hear(&mut bot, ball_is_janes());
        let granted = commands::testing::Call::Grant(ball(), Uuid::from_bytes([0xB5; 16]), 0x4);
        assert!(asked(&mut bot).contains(&granted));
        assert_eq!(requests(&got), []);
        // So is a teleport offer under `accepttp`.
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        collar_holds(&mut bot, "accepttp");
        hear(&mut bot, janes_offer(1));
        assert_eq!(asked(&mut bot), [commands::testing::Call::AcceptTp(Uuid::from_bytes([1; 16]))]);
        assert_eq!(requests(&got), []);
        // A script that asks for what the bot never grants is no request.
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        hear(&mut bot, ball_asks(0x2 | 0x10, None));
        assert_eq!(requests(&got), []);
    }

    #[test]
    fn a_teleport_offer_the_bot_asked_for_fires_no_request_event() {
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        ok(&mut bot, &format!("requesttp\t{}", jane2()));
        asked(&mut bot);
        hear(&mut bot, janes_offer(1));
        assert_eq!(asked(&mut bot), [commands::testing::Call::AcceptTp(Uuid::from_bytes([1; 16]))]);
        assert_eq!(requests(&got), []);
    }

    #[test]
    fn a_request_put_back_fires_no_second_event() {
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        hear(&mut bot, notecard_from_jane(4));
        assert_eq!(requests(&got).len(), 1);
        // `accept inventory`, and the folder for it cannot be found.
        let answer = send(&mut bot, "accept\tinventory");
        let (job, _, _) = bot.grid_mut().jobs.remove(0);
        assert_eq!(command(&mut bot, "perms\twaiting"), Response::Ok(None));
        testing::inventory_answered(&mut bot, job, Err(inventory::Failed::Reason("no such folder".to_string())));
        assert_eq!(answer.try_recv(), Ok(Response::Error("no such folder".to_string())));
        // The offer waits again, under its number.
        bot.take_arrivals(Instant::now());
        assert!(ok(&mut bot, "perms\twaiting").starts_with("1\t"));
        assert_eq!(requests(&got), []);
    }

    #[test]
    fn a_request_replaced_before_its_event_fires_none() {
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        // The simulator cannot be asked who owns the object: each
        // request begins to wait as it comes, and the script asks twice
        // before the bot has handed out the first.
        bot.grid_mut().offline = true;
        let now = Instant::now();
        assert!(matches!(bot.apply(ball_asks(0x4, None), now), Flow::Continue));
        assert!(matches!(bot.apply(ball_asks(0x10, None), now), Flow::Continue));
        bot.take_arrivals(now);
        let fired = requests(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!((fired[0].number, fired[0].kinds.as_slice()), (2, [perms::Kind::Anim].as_slice()));
        // One line, for the request that waits.
        let told = bot.commands.take_told();
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].starts_with("permission request (anim)"), "{told:?}");
        // So does one the session's end took with it.
        assert!(matches!(bot.apply(janes_offer(1), now), Flow::Continue));
        bot.drop_session();
        bot.take_arrivals(now);
        assert_eq!(requests(&got), []);
    }

    #[test]
    fn the_handlers_act_on_a_request_before_the_log_says_it_waits() {
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        // The handler accepts the offer it is handed.
        got.give("accept\tinventory\t#1");
        hear(&mut bot, notecard_from_jane(4));
        assert_eq!(requests(&got).len(), 1);
        assert_eq!(bot.grid_mut().jobs.len(), 1, "the folder for the notecard is being looked for");
        // It does not wait any more: no line says it does, and no module
        // is told of a request that waits.
        let told = bot.commands.take_told();
        assert!(told.iter().all(|line| !line.contains("waits")), "{told:?}");
        assert_eq!(command(&mut bot, "perms\twaiting"), Response::Ok(None));
        // A request no handler takes is written after the handlers were
        // asked, and waits.
        hear(&mut bot, notecard_from_jane(5));
        assert!(got.nexts() > 0);
        let told = bot.commands.take_told();
        assert!(
            told.last()
                .is_some_and(|line| line.ends_with("waits; `rslbot ctl accept inventory` accepts it")),
            "{told:?}"
        );
    }

    #[test]
    fn the_answer_to_an_inventory_offer_of_the_avatars_is_logged_and_nothing_sent() {
        // Scenarios "Accepted" and "Declined" of "The recipient's answer".
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        commands::take_log();
        for accepted in [true, false] {
            let answer = SessionEvent::InventoryAnswer {
                from: jane2(),
                name: "Jane Doe".to_string(),
                accepted,
            };
            assert!(matches!(bot.apply(answer, Instant::now()), Flow::Continue));
        }
        assert_eq!(
            commands::take_log(),
            [
                format!("Jane Doe <{}> accepted an inventory offer of the avatar's", jane2()),
                format!("Jane Doe <{}> declined an inventory offer of the avatar's", jane2()),
            ]
        );
        assert!(bot.grid_mut().calls.is_empty());
        assert!(bot.grid_mut().jobs.is_empty());
        // No request, and nothing else for the handlers.
        assert_eq!(requests(&got), []);
        assert_eq!(command(&mut bot, "perms\twaiting"), Response::Ok(None));
    }

    #[test]
    fn share_leaves_what_others_give_the_avatar_alone() {
        // Scenario "Receiving is not giving": with and without `share`,
        // the offer a handler accepts is filed in the same way.
        for held in [false, true] {
            let (mut bot, got) = recorded_by(full(), &REQUESTS);
            if held {
                collar_holds(&mut bot, "share");
                collar_holds(&mut bot, "share_sec");
            }
            got.give("accept\tinventory\t#1");
            hear(&mut bot, notecard_from_jane(4));
            assert_eq!(requests(&got).len(), 1, "{held}");
            let jobs = std::mem::take(&mut bot.grid_mut().jobs);
            let [(id, _, inventory::What::SystemFolder(inventory::ASSET_NOTECARD))] = jobs[..] else {
                panic!("the look for the notecards folder, got {jobs:?}")
            };
            let notecards = Uuid::from_bytes([0x70; 16]);
            testing::inventory_answered(&mut bot, id, Ok(inventory::Outcome::Folder(notecards)));
            assert_eq!(
                std::mem::take(&mut bot.grid_mut().calls),
                [commands::testing::Call::AcceptInventory(
                    jane2(),
                    false,
                    Uuid::from_bytes([4; 16]),
                    notecards
                )],
                "{held}"
            );
        }
    }

    // -------------------------------------- what a handler can ask the bot

    #[test]
    fn a_handler_is_told_whether_an_avatar_is_a_friend() {
        // Scenario "A friend" of "What a handler can ask the bot".
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        let john = Uuid::from_bytes([3; 16]);
        bot.grid_mut().friends = russel_protocol::friends::Friends::new(&[(jane2(), 1)]);
        got.ask(&[jane2(), john], &[], &[]);
        hear(&mut bot, janes_offer(1));
        assert_eq!(requests(&got).len(), 1);
        assert_eq!(got.seen().friends, [Some(true), Some(false)]);
        // A friendship that ended is none the next time it is asked.
        bot.grid_mut().friends.ended(jane2());
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().friends, [Some(false), Some(false)]);
    }

    #[test]
    fn a_handler_is_told_how_many_friends_the_avatar_has() {
        // Scenario "How many friends" of "What a handler can ask the bot".
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        let john = Uuid::from_bytes([3; 16]);
        bot.grid_mut().friends = russel_protocol::friends::Friends::new(&[(jane2(), 1), (john, 1)]);
        got.ask(&[jane2(), john], &[], &[]);
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().friend_count, Some(2));
        bot.grid_mut().friends.ended(john);
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().friend_count, Some(1));
    }

    #[test]
    fn a_handler_is_not_told_of_groups_the_grid_has_not_listed() {
        // Scenario "Groups not known" of "What a handler can ask the bot".
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        let builders = crate::groups::testing::builders();
        let dancers = Uuid::from_bytes([0xD1; 16]);
        got.ask(&[], &[builders, dancers], &[]);
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().members, [None, None]);
        // Scenario "How many, not known": nor how many there are.
        assert_eq!(got.seen().group_count, None);
        // The grid lists the groups: yes for one of them, no for another.
        assert_eq!(in_builders(&mut bot), builders);
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().members, [Some(true), Some(false)]);
        assert_eq!(got.seen().group_count, Some(1));
    }

    #[test]
    fn a_handler_is_told_whether_a_request_still_waits() {
        // Scenario "A request that was answered" of "What a handler can
        // ask the bot".
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        got.ask(&[], &[], &[1, 2]);
        hear(&mut bot, janes_offer(1));
        assert_eq!(got.seen().waits, [true, false]);
        ok(&mut bot, "decline	tp	#1");
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().waits, [false, false]);
        // One that was accepted does not wait either.
        hear(&mut bot, notecard_from_jane(4));
        assert_eq!(got.seen().waits, [false, true]);
        let _answer = send(&mut bot, "accept	inventory	#2");
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().waits, [false, false]);
    }

    #[test]
    fn a_handler_is_told_the_bots_own_avatar_from_the_first_login_on() {
        // Scenario "No avatar before the first login" of "What a handler
        // can ask the bot": the bot does not know it yet.
        let (handler, got) = recording("recorder", &REQUESTS);
        let mut bot = bot_with(full(), vec![handler]);
        let now = Instant::now();
        bot.service_handlers(now);
        assert_eq!(got.seen().me, None);
        // Scenario "Its own avatar": the UUID the login gave and the name
        // the bot logs in with.
        let agent = Uuid::from_bytes([0xA9; 16]);
        bot.logged_in_as(agent);
        bot.service_handlers(now);
        let me = events::Avatar {
            uuid: agent,
            name: Some(format!("{} {}", bot.config.first_name, bot.config.last_name)),
            display_name: None,
        };
        assert_eq!(got.seen().me, Some(me.clone()));
        assert_eq!(bot.agent(), agent);
        // And again after that session was lost.
        bot.drop_session();
        bot.service_handlers(now);
        assert_eq!(got.seen().me, Some(me.clone()));
        // The display name is there once the bot has looked its own
        // avatar up; the name stays the one of the config.
        let names = names::Names {
            legacy: "sit bot".into(),
            display: "Sitter".into(),
        };
        bot.names_resolved(vec![(agent, names)], Vec::new(), now);
        bot.service_handlers(now);
        let shown = events::Avatar {
            display_name: Some("Sitter".into()),
            ..me
        };
        assert_eq!(got.seen().me, Some(shown));
        // A later login is for the avatar it says.
        let other = Uuid::from_bytes([0xAA; 16]);
        bot.logged_in_as(other);
        bot.service_handlers(now);
        assert_eq!(got.seen().me.map(|me| me.uuid), Some(other));
    }

    #[test]
    fn on_the_stand_in_grid_the_bots_own_avatar_is_its_agent() {
        let (mut bot, got) = recorded_by(full(), &REQUESTS);
        let own = bot.grid_mut().own;
        hear(&mut bot, janes_offer(1));
        let me = got.seen().me.expect("the bot's own avatar");
        assert_eq!(me.uuid, own);
        assert_eq!(me.name, Some(format!("{} {}", bot.config.first_name, bot.config.last_name)));
        // A simulator that does not answer leaves it known.
        bot.grid_mut().offline = true;
        bot.service_handlers(Instant::now());
        assert_eq!(got.seen().me, Some(me));
    }

    #[test]
    fn a_handler_is_told_neither_list_without_a_session() {
        // A bot that has not logged in knows neither.
        let (handler, got) = recording("recorder", &[]);
        let mut bot = bot_with(full(), vec![handler]);
        let builders = crate::groups::testing::builders();
        got.ask(&[jane2()], &[builders], &[1]);
        bot.service_handlers(Instant::now());
        let seen = got.seen();
        assert_eq!((seen.friends, seen.members, seen.waits), (vec![None], vec![None], vec![false]));
        // Scenario "How many, not known": nor how many friends or groups.
        assert_eq!((seen.friend_count, seen.group_count), (None, None));
        // In a session it knows both.
        let (mut bot, got) = recorded_by(full(), &[]);
        got.ask(&[jane2()], &[builders], &[]);
        bot.grid_mut().friends = russel_protocol::friends::Friends::new(&[(jane2(), 1)]);
        in_builders(&mut bot);
        bot.service_handlers(Instant::now());
        let seen = got.seen();
        assert_eq!((seen.friends, seen.members), (vec![Some(true)], vec![Some(true)]));
        assert_eq!((seen.friend_count, seen.group_count), (Some(1), Some(1)));
        // The session is lost: both are unknown, and the groups stay so
        // after the next login until the grid has listed them.
        hear(&mut bot, SessionEvent::Lost("kicked".to_string()));
        bot.grid_mut().offline = true;
        bot.service_handlers(Instant::now());
        let seen = got.seen();
        assert_eq!((seen.friends, seen.members), (vec![None], vec![None]));
        assert_eq!((seen.friend_count, seen.group_count), (None, None));
        bot.grid_mut().offline = false;
        bot.service_handlers(Instant::now());
        let seen = got.seen();
        assert_eq!((seen.friends, seen.members), (vec![Some(true)], vec![None]));
        assert_eq!((seen.friend_count, seen.group_count), (Some(1), None));
    }

    #[test]
    fn perms_waiting_and_the_newer_requests_reach_the_commands_from_the_session() {
        let mut bot = holder(rlv_on());
        assert_eq!(command(&mut bot, "perms\twaiting"), Response::Ok(None));
        assert!(matches!(bot.apply(janes_offer(1), Instant::now()), Flow::Continue));
        let ann = Uuid::from_bytes([7; 16]);
        let offer = SessionEvent::FriendshipOffered {
            from: ann,
            name: "Ann Poe".to_string(),
            transaction: Uuid::from_bytes([8; 16]),
            text: "Will you be my friend?".to_string(),
        };
        assert!(matches!(bot.apply(offer, Instant::now()), Flow::Continue));
        let asked = SessionEvent::TeleportRequested {
            from: ann,
            name: "Ann Poe".to_string(),
            text: "may I come over?".to_string(),
        };
        assert!(matches!(bot.apply(asked, Instant::now()), Flow::Continue));
        assert!(!bot.is_manual());
        let kinds = |bot: &mut Bot| -> Vec<String> {
            let listing = ok(bot, "perms\twaiting");
            listing.lines().map(|line| line.split('\t').nth(2).unwrap().to_string()).collect()
        };
        assert_eq!(kinds(&mut bot), ["tp", "friend", "tprequest"]);
        // The page's own listing is not logged and leaves an override.
        bot.commands.take_told();
        commands::take_refusals();
        ok(&mut bot, "rlv\tmode\toverride");
        let (reply, answer) = mpsc::channel();
        let request = Request::decode(b"perms\twaiting").unwrap();
        bot.control_as(request, reply, true, Interface::Web, Instant::now());
        assert!(matches!(answer.try_recv(), Ok(Response::Ok(Some(text))) if text.lines().count() == 3));
        assert_eq!(bot.commands.take_told(), [] as [String; 0]);
        assert_eq!(commands::take_refusals(), [] as [String; 0]);
        // Nor is the operator's the exempt command of an override.
        assert_eq!(kinds(&mut bot).len(), 3);
        assert!(ok(&mut bot, "rlv\tstatus").contains("rlv: override"));
        // The session's end takes them all, and the page is told.
        assert!(bot.commands.take_requests_changed());
        bot.drop_session();
        assert!(bot.commands.take_requests_changed());
        assert_eq!(command(&mut bot, "perms\twaiting"), Response::Ok(None));
        // `decline` and `addfriend` need the avatar in a region.
        for line in ["decline\ttp", "decline\tfriend\t#2", "addfriend\tAnn Poe"] {
            assert_eq!(refused(&mut bot, line), session::NOT_CONNECTED, "{line}");
        }
        assert!(!bot.is_manual());
    }

    // ---------------------------------------------------------- modules

    // ----------------------------------------------------------- local chat

    /// Every `chat` event, and what the bot says on command.
    const CHAT: [&str; 8] = [
        "chat:whisper",
        "chat:say",
        "chat:shout",
        "chat:debug",
        "chat:region",
        "chat:owner",
        "chat:direct",
        "sent:chat",
    ];

    fn john_id() -> Uuid {
        Uuid::from_bytes([0x2b; 16])
    }

    fn avatar(id: Uuid, name: &str) -> session::Source {
        session::Source::Avatar {
            id,
            name: name.to_string(),
        }
    }

    fn jane() -> session::Source {
        avatar(jane_id(), "Jane Doe")
    }

    fn john() -> session::Source {
        avatar(john_id(), "John Roe")
    }

    /// An object named `Ticker` that this avatar owns.
    fn ticker(owner: Uuid) -> session::Source {
        session::Source::Object {
            id: Some(Uuid::from_bytes([0x71; 16])),
            name: "Ticker".to_string(),
            owner,
            group_owned: false,
        }
    }

    /// A line of local chat of this kind.
    fn line(kind: &str, source: session::Source, text: &str) -> SessionEvent {
        SessionEvent::Chat(session::Message {
            kind: kind.to_string(),
            source,
            sent_at: None,
            text: text.to_string(),
        })
    }

    /// The `chat` events the handler was handed since the last look: the
    /// name, who said the line and the text.
    fn heard(got: &Recording) -> Vec<(&'static str, String, String)> {
        let handed = got.events();
        let chat = |event: &events::Event| match event {
            events::Event::Chat(chat) => {
                let sender = match &chat.sender {
                    events::Sender::Avatar(avatar) => avatar.name.clone().unwrap_or_default(),
                    events::Sender::Object(object) => object.name.clone(),
                    events::Sender::System(system) => system.name.clone(),
                };
                Some((event.name(), sender, chat.text.clone()))
            }
            _ => None,
        };
        handed.iter().filter_map(chat).collect()
    }

    fn heard_as(name: &'static str, sender: &str, text: &str) -> (&'static str, String, String) {
        (name, sender.to_string(), text.to_string())
    }

    /// The `sent:chat` events the handler was handed since the last look.
    fn spoken(got: &Recording) -> Vec<events::SentChat> {
        let sent = |event| match event {
            events::Event::SentChat(sent) => Some(sent),
            _ => None,
        };
        got.events().into_iter().filter_map(sent).collect()
    }

    /// A second object of the avatar's that sends RLV commands.
    fn relay() -> Issuer {
        Issuer {
            id: Uuid::from_bytes([8; 16]),
            name: "Relay".to_string(),
            operator: false,
        }
    }

    #[test]
    fn a_line_of_local_chat_fires_one_event_of_its_kind() {
        let (mut bot, got) = recorded_by(full(), &CHAT);
        // Scenario "An avatar speaks" of "Chat events".
        hear(&mut bot, line("say", jane(), "hello"));
        let handed = got.events();
        let [events::Event::Chat(chat)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!(
            (handed[0].name(), chat.kind, chat.text.as_str()),
            ("chat:say", events::ChatKind::Say, "hello")
        );
        let events::Sender::Avatar(sender) = &chat.sender else {
            panic!("{chat:?}")
        };
        assert_eq!((sender.uuid, sender.name.as_deref()), (jane_id(), Some("Jane Doe")));
        // It does not wait for a name: the display name is not known yet.
        assert_eq!(sender.display_name, None);
        // Scenario "Volume".
        hear(&mut bot, line("shout", jane(), "over here"));
        hear(&mut bot, line("whisper", jane(), "psst"));
        assert_eq!(
            heard(&got),
            [
                heard_as("chat:shout", "Jane Doe", "over here"),
                heard_as("chat:whisper", "Jane Doe", "psst")
            ]
        );
        // Scenario "A script speaks to its owner".
        let own = bot.grid_mut().own;
        hear(&mut bot, line("owner", ticker(own), "ready"));
        let handed = got.events();
        let [events::Event::Chat(chat)] = &handed[..] else {
            panic!("{handed:?}")
        };
        assert_eq!(handed[0].name(), "chat:owner");
        assert!(matches!(&chat.sender, events::Sender::Object(object) if object.name == "Ticker"));
        // Scenario "The family": every kind is a `chat` event.
        hear(&mut bot, line("say", jane(), "hello"));
        hear(&mut bot, line("direct", ticker(jane_id()), "tick"));
        hear(&mut bot, line("region", ticker(jane_id()), "tock"));
        hear(&mut bot, line("debug", ticker(jane_id()), "Script error"));
        let names: Vec<&str> = heard(&got).into_iter().map(|(name, _, _)| name).collect();
        assert_eq!(names, ["chat:say", "chat:direct", "chat:region", "chat:debug"]);
        // Every line is in the message log, as before.
        assert_eq!(recorded(&mut bot).len(), 8);
        // Nothing was asked of the simulator, and a handler that does
        // not want chat is handed none.
        assert_eq!(asked(&mut bot), []);
        got.want(&["im:avatar"]);
        hear(&mut bot, line("say", jane(), "hello"));
        assert_eq!(got.events(), []);
    }

    #[test]
    fn an_rlv_command_is_chat_too() {
        // Scenario "An RLV command is chat too" of "Chat events": RLV
        // has the line as it has it without a handler, and the line is
        // an event with the text as it was said.
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        let mut plain = on_grid(rlv_on());
        for bot in [&mut bot, &mut plain] {
            hear(bot, owner_say("@sendim=n"));
            assert!(bot.rlv.has_waiting());
            assert_eq!(recorded(bot), [pair("owner", "@sendim=n")]);
        }
        assert_eq!(heard(&got), [heard_as("chat:owner", "Collar", "@sendim=n")]);
        // With RLV off it is chat and nothing else.
        let (mut off, got) = recorded_by(full(), &CHAT);
        hear(&mut off, owner_say("@sendim=n"));
        assert!(!off.rlv.has_waiting());
        assert_eq!(heard(&got), [heard_as("chat:owner", "Collar", "@sendim=n")]);
    }

    #[test]
    fn the_avatars_own_line_fires_no_chat_event() {
        // Scenario "The avatar's own line" of "Chat that fires no event".
        let (mut bot, got) = recorded_by(full(), &CHAT);
        let own = bot.grid_mut().own;
        assert_eq!(command(&mut bot, "say\thello"), Response::Ok(None));
        // The simulator sends the line back.
        hear(&mut bot, line("say", avatar(own, "sit bot"), "hello"));
        let handed = got.events();
        let names: Vec<&str> = handed.iter().map(events::Event::name).collect();
        assert_eq!(names, ["sent:chat"]);
        assert_eq!(recorded(&mut bot), [pair("say", "hello")]);
        // At any volume, and whatever the line says.
        for kind in ["whisper", "shout", "say"] {
            hear(&mut bot, line(kind, avatar(own, "sit bot"), "/me waves"));
        }
        assert_eq!(got.events(), []);
        // What an object of the avatar's own says is not the avatar's.
        hear(&mut bot, line("say", ticker(own), "tick"));
        assert_eq!(heard(&got), [heard_as("chat:say", "Ticker", "tick")]);
    }

    #[test]
    fn a_chat_type_the_bot_does_not_know_fires_no_event() {
        // Scenario "A chat type the bot does not know".
        let (mut bot, got) = recorded_by(full(), &CHAT);
        hear(&mut bot, line("type-42", jane(), "hello"));
        assert_eq!(got.events(), []);
        assert_eq!(recorded(&mut bot), [pair("type-42", "hello")]);
    }

    #[test]
    fn recvchat_keeps_chat_from_the_handlers_and_not_from_the_log() {
        let jane_too = format!("@recvchat:{}=add", jane_id());
        // Scenario "Chat hidden" of "Chat the avatar hears", and "Hidden
        // by RLV" of "Chat that fires no event".
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        says(&mut bot, &collar(), "@recvchat=n");
        hear(&mut bot, line("say", jane(), "hello"));
        assert_eq!(got.events(), []);
        assert_eq!(recorded(&mut bot), [pair("say", "hello")]);
        // Scenario "An object", whoever owns it, and at any volume.
        let own = bot.grid_mut().own;
        hear(&mut bot, line("say", ticker(jane_id()), "tick"));
        hear(&mut bot, line("say", ticker(own), "tick"));
        hear(&mut bot, line("shout", jane(), "HELLO"));
        hear(&mut bot, line("whisper", jane(), "psst"));
        hear(&mut bot, line("region", ticker(jane_id()), "tock"));
        hear(&mut bot, line("debug", ticker(jane_id()), "Script error"));
        assert_eq!(got.events(), []);
        assert_eq!(recorded(&mut bot).len(), 6);
        // Scenario "To the owner and to the avatar alone".
        hear(&mut bot, line("owner", ticker(own), "locked"));
        hear(&mut bot, line("direct", ticker(jane_id()), "psst"));
        assert_eq!(
            heard(&got),
            [
                heard_as("chat:owner", "Ticker", "locked"),
                heard_as("chat:direct", "Ticker", "psst")
            ]
        );
        // Scenario "Exception".
        says(&mut bot, &collar(), &jane_too);
        hear(&mut bot, line("say", jane(), "hi"));
        hear(&mut bot, line("say", john(), "hi"));
        assert_eq!(heard(&got), [heard_as("chat:say", "Jane Doe", "hi")]);
        // Lifted, everything is heard again.
        says(&mut bot, &collar(), "@recvchat=y");
        hear(&mut bot, line("say", john(), "hi"));
        assert_eq!(heard(&got), [heard_as("chat:say", "John Roe", "hi")]);
        // Scenario "Secure exception": the relay's does not count.
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        says(&mut bot, &collar(), "@recvchat_sec=n");
        says(&mut bot, &relay(), &jane_too);
        hear(&mut bot, line("say", jane(), "hi"));
        assert_eq!(got.events(), []);
        says(&mut bot, &collar(), &jane_too);
        hear(&mut bot, line("say", jane(), "hi again"));
        assert_eq!(heard(&got), [heard_as("chat:say", "Jane Doe", "hi again")]);
        // Scenario "One speaker hidden": Jane and what she owns.
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        says(&mut bot, &collar(), &format!("@recvchatfrom:{}=add", jane_id()));
        hear(&mut bot, line("say", jane(), "hi"));
        hear(&mut bot, line("say", ticker(jane_id()), "hi"));
        hear(&mut bot, line("say", john(), "hi"));
        assert_eq!(heard(&got), [heard_as("chat:say", "John Roe", "hi")]);
        assert_eq!(recorded(&mut bot), [pair("say", "hi"), pair("say", "hi"), pair("say", "hi")]);
        // With RLV off a restriction that is kept hides nothing.
        ok(&mut bot, "rlv\tmode\toff");
        hear(&mut bot, line("say", jane(), "hi"));
        assert_eq!(heard(&got), [heard_as("chat:say", "Jane Doe", "hi")]);
    }

    #[test]
    fn recvemote_keeps_emotes_from_the_handlers_and_recvchat_does_not() {
        // Scenario "An emote under recvchat" of "Emotes the avatar hears".
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        says(&mut bot, &collar(), "@recvchat=n");
        hear(&mut bot, line("say", jane(), "/me waves at everyone"));
        assert_eq!(heard(&got), [heard_as("chat:say", "Jane Doe", "/me waves at everyone")]);
        // Scenario "Emote hidden".
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        says(&mut bot, &collar(), "@recvemote=n");
        hear(&mut bot, line("say", jane(), "/me waves"));
        hear(&mut bot, line("say", jane(), "hello"));
        assert_eq!(heard(&got), [heard_as("chat:say", "Jane Doe", "hello")]);
        assert_eq!(recorded(&mut bot), [pair("say", "/me waves"), pair("say", "hello")]);
        // Scenario "One avatar's emotes".
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        says(&mut bot, &collar(), &format!("@recvemotefrom:{}=add", jane_id()));
        hear(&mut bot, line("say", jane(), "/me nods"));
        hear(&mut bot, line("say", john(), "/me nods"));
        assert_eq!(heard(&got), [heard_as("chat:say", "John Roe", "/me nods")]);
        assert_eq!(recorded(&mut bot).len(), 2);
    }

    #[test]
    fn a_line_said_on_command_fires_one_sent_event() {
        use events::SentBy;
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        // Scenario "Operator's line" of "Sent chat events".
        assert_eq!(command(&mut bot, "say\thello there"), Response::Ok(None));
        let fired = spoken(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!(
            (fired[0].text.as_str(), fired[0].channel, fired[0].by),
            ("hello there", 0, SentBy::Operator)
        );
        let event = events::Event::SentChat(fired[0].clone());
        let record = event.record();
        assert_eq!(record.at(&["auto".to_string()]), events::Value::Bool(false));
        assert_eq!(record.at(&["to".to_string()]), events::Value::Absent);
        // Scenario "On a channel".
        command(&mut bot, "say\t/5 open");
        let fired = spoken(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!((fired[0].text.as_str(), fired[0].channel), ("open", 5));
        // `shout` and `whisper` say a line as well.
        command(&mut bot, "shout\tover here");
        command(&mut bot, "whisper\tpsst");
        let fired = spoken(&got);
        let texts: Vec<(&str, i32)> = fired.iter().map(|sent| (sent.text.as_str(), sent.channel)).collect();
        assert_eq!(texts, [("over here", 0), ("psst", 0)]);
        // Scenario "Line of a handler".
        got.give("say\thello");
        assert!(bot.service_handlers(Instant::now()));
        let fired = spoken(&got);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!((fired[0].text.as_str(), fired[0].by), ("hello", SentBy::Handler));
        assert_eq!(got.answers(), [Response::Ok(None)]);
        asked(&mut bot);
        // Scenario "Redirected by RLV": where it went, and not channel 0.
        says(&mut bot, &collar(), "@redirchat:8=add");
        assert!(matches!(command(&mut bot, "say\thello"), Response::Ok(Some(_))));
        let fired = spoken(&got);
        let channels: Vec<i32> = fired.iter().map(|sent| sent.channel).collect();
        assert_eq!(channels, [8]);
        assert_eq!(asked(&mut bot), [commands::testing::Call::Say(8, 1, "hello".to_string())]);
        // Two channels are two events.
        says(&mut bot, &relay(), "@redirchat:9=add");
        command(&mut bot, "say\thello");
        let channels: Vec<i32> = spoken(&got).iter().map(|sent| sent.channel).collect();
        assert_eq!(channels, [8, 9]);
    }

    #[test]
    fn a_refused_line_fires_no_sent_event() {
        // Scenario "Refused line" of "Sent chat events": between logins.
        let (handler, got) = recording("recorder", &CHAT);
        let mut bot = bot_with(rlv_on(), vec![handler]);
        assert_eq!(refused(&mut bot, "say\thello"), session::NOT_CONNECTED);
        assert_eq!(got.events(), []);
        // A simulator that takes nothing, a text that is none, and RLV.
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        bot.grid_mut().offline = true;
        refused(&mut bot, "say\thello");
        bot.grid_mut().offline = false;
        assert!(refused(&mut bot, "say\t/5").contains("no text"));
        says(&mut bot, &collar(), "@sendchat=n");
        assert!(refused(&mut bot, "say\thello").contains("sendchat"));
        assert_eq!(got.events(), []);
        assert_eq!(asked(&mut bot), []);
    }

    #[test]
    fn what_the_bot_says_without_a_command_fires_no_sent_event() {
        use commands::testing::Call;
        let (mut bot, got) = recorded_by(rlv_on(), &CHAT);
        // Scenario "Answer to a query" of "Chat the bot says without a
        // command".
        says(&mut bot, &collar(), "@versionnew=2222");
        assert!(matches!(&asked(&mut bot)[..], [Call::Say(2222, 1, _)]));
        assert_eq!(got.events(), []);
        // Scenario "Answer to a dialog".
        for _ in 0..5 {
            hear(&mut bot, yes_or_no(1));
        }
        hear(
            &mut bot,
            SessionEvent::Dialog(crate::dialogs::testing::menu(-7700, &["Red", "Green"])),
        );
        assert!(ok(&mut bot, "dialog\tanswer\t6\tGreen").contains("answered dialog 6"));
        assert!(matches!(&asked(&mut bot)[..], [Call::AnswerDialog(_, -7700, 1, label)] if label == "Green"));
        // And one on channel 0, where the avatar says the label.
        hear(&mut bot, yes_or_no(0));
        assert!(ok(&mut bot, "dialog\tanswer\t7\tYes").contains("answered dialog 7"));
        assert!(matches!(&asked(&mut bot)[..], [Call::AnswerDialog(_, 0, 0, label)] if label == "Yes"));
        assert_eq!(got.events(), []);
    }

    mod modules {
        use super::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        type Calls = Rc<RefCell<Vec<String>>>;

        /// A module that writes down what it is told, under its
        /// interface's name. Its own events are command lines, which it
        /// asks the bot to carry out.
        struct Spy {
            interface: Interface,
            calls: Calls,
            /// Where the answer to the request it made last arrives.
            answers: Rc<RefCell<Option<Receiver<Response>>>>,
        }

        impl Spy {
            fn note(&self, what: String) {
                self.calls.borrow_mut().push(format!("{}: {what}", self.interface));
            }
        }

        impl Module for Spy {
            fn interface(&self) -> Interface {
                self.interface
            }

            fn start(&mut self) {
                self.note("start".into());
            }

            fn stop(&mut self) {
                self.note("stop".into());
            }

            fn message(&mut self, record: &msglog::Record, _now: Instant) {
                self.note(format!("message {}", record.text));
            }

            fn transaction(&mut self, transaction: &txlog::Transaction) {
                self.note(format!("transaction {}", transaction.amount));
            }

            fn group_message(&mut self, message: &grouplog::GroupMessage) {
                self.note(format!("group message {}", message.text));
            }

            fn changed(&mut self, change: &Change) {
                self.note(match change {
                    Change::DialogBegan(dialog) => format!("dialog {} began", dialog.number),
                    Change::DialogClosed(dialog, _) => format!("dialog {} closed", dialog.number),
                    Change::Groups(groups) => format!("groups {}", groups.len()),
                    Change::Dialogs => "dialogs".into(),
                    Change::Requests => "requests".into(),
                    Change::Scripts => "scripts".into(),
                });
            }

            fn turn(&mut self, view: &dyn View) {
                self.note(format!("turn in {:?}, stopping {}", view.region(), view.stopping()));
            }

            fn event(&mut self, event: Box<dyn std::any::Any + Send>, view: &dyn View) -> Option<Asked> {
                let line = event.downcast::<&str>().expect("a command line");
                self.note(format!("event {line}, {} waiting", view.dialogs_waiting().len()));
                let (reply, answer) = mpsc::channel();
                *self.answers.borrow_mut() = Some(answer);
                Some(Asked {
                    request: Request::decode(line.as_bytes()).ok()?,
                    reply,
                    own: false,
                    at_once: true,
                })
            }

            fn answered(&mut self) {
                self.note("answered".into());
            }

            fn xmpp(&mut self, request: &XmppRequest, _view: &dyn View) -> Option<Result<String, String>> {
                (self.interface == Interface::Xmpp).then(|| {
                    self.note(format!("xmpp {request:?}"));
                    Ok("the gateway's answer".to_string())
                })
            }

            fn as_any(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }

        /// A bot with a spy for each of `interfaces`, what they write
        /// down, and where the answers to their requests arrive.
        fn spied(config: Config, interfaces: &[Interface]) -> (Bot, Calls, Rc<RefCell<Option<Receiver<Response>>>>) {
            let (calls, answers) = (Calls::default(), Rc::new(RefCell::new(None)));
            let spy = |interface: &Interface| -> Box<dyn Module> {
                Box::new(Spy {
                    interface: *interface,
                    calls: calls.clone(),
                    answers: answers.clone(),
                })
            };
            let (events, _incoming) = mpsc::channel();
            let bot = Bot::new(config, Logs::none(), events, interfaces.iter().map(spy).collect(), Vec::new());
            (bot, calls, answers)
        }

        fn taken(calls: &Calls) -> Vec<String> {
            std::mem::take(&mut *calls.borrow_mut())
        }

        #[test]
        fn modules_are_told_what_is_recorded_in_their_order() {
            let (mut bot, calls, _) = spied(full(), &[Interface::Xmpp, Interface::Web]);
            let now = Instant::now();
            let jane = Uuid::from_bytes([0x1a; 16]);
            let names = names::Names {
                legacy: "Jane Doe".into(),
                display: "Janey".into(),
            };
            bot.names_resolved(vec![(jane, names)], vec![], now);
            let message = session::Message {
                kind: "say".into(),
                source: session::Source::Avatar {
                    id: jane,
                    name: "Jane Doe".into(),
                },
                sent_at: None,
                text: "hi".into(),
            };
            bot.record(Channel::Chat, message, now);
            bot.service_messages();
            assert_eq!(taken(&calls), ["xmpp: message hi", "web: message hi"]);
            // A group message the bot records, written on its way out.
            let line = crate::grouplog::testing::chat("to all");
            bot.recorder.push_group(line, now);
            bot.flush_messages();
            assert_eq!(taken(&calls), ["xmpp: group message to all", "web: group message to all"]);
        }

        #[test]
        fn modules_are_told_what_changed() {
            let (mut bot, calls, _) = spied(full(), &[Interface::Web]);
            bot.grid = Some(commands::testing::FakeGrid::default());
            hear(&mut bot, SessionEvent::Dialog(crate::dialogs::testing::menu(-7, &["Red"])));
            let builders = crate::groups::testing::builders();
            hear(
                &mut bot,
                SessionEvent::Groups(vec![crate::groups::testing::member(builders, "Builders", 0, true)]),
            );
            assert_eq!(taken(&calls), [] as [&str; 0]);
            bot.pass_changes();
            assert_eq!(taken(&calls), ["web: dialog 1 began", "web: groups 1", "web: dialogs"]);
            // Nothing changed since.
            bot.pass_changes();
            assert_eq!(taken(&calls), [] as [&str; 0]);
            ok(&mut bot, "dialog\tignore\t1");
            bot.pass_changes();
            assert_eq!(taken(&calls), ["web: dialog 1 closed", "web: dialogs"]);
        }

        #[test]
        fn the_handlers_have_a_dialog_before_the_modules_are_told() {
            use crate::control::DialogRequest;
            use crate::dialogs::testing::{menu, text_box};
            const DIALOGS: [&str; 4] = ["dialog:buttons", "dialog:text", "dialog_closed:answered", "dialog_closed:ignored"];
            let (handler, got) = crate::handler::testing::recording("recorder", &DIALOGS);
            let (mut bot, calls, _) = spied(full(), &[Interface::Web]);
            bot.handlers = Set::new(vec![handler]);
            bot.grid = Some(commands::testing::FakeGrid::default());
            let names = |got: &crate::handler::testing::Recording| -> Vec<String> {
                let line = |event: &events::Event| match event {
                    events::Event::Dialog(shown) => format!("{} {}", event.name(), shown.number),
                    events::Event::DialogClosed(closed) => format!("{} {} {}", event.name(), closed.dialog.number, closed.by.name()),
                    other => other.name().to_string(),
                };
                got.events().iter().map(line).collect()
            };
            let shows = |bot: &mut Bot, received| hear(bot, SessionEvent::Dialog(received));
            // In one pass: two dialogs begin, a third replaces the first,
            // one is answered and one ignored.
            shows(&mut bot, menu(-7700, &["Red", "Green"]));
            shows(&mut bot, text_box(-7701));
            shows(&mut bot, menu(-7700, &["Yes", "No"]));
            ok(&mut bot, "dialog\tanswer\t3\tYes");
            // The XMPP gateway's reply, which a module sends.
            let (reply, _answer) = mpsc::channel();
            let request = Request::Dialog(DialogRequest::Ignore("2".into()));
            bot.control_as(request, reply, false, Interface::Xmpp, Instant::now());
            assert_eq!(
                names(&got),
                [
                    "dialog:buttons 1",
                    "dialog:text 2",
                    "dialog:buttons 3",
                    "dialog_closed:answered 3 operator",
                    "dialog_closed:ignored 2 operator"
                ]
            );
            assert_eq!(taken(&calls), [] as [&str; 0]);
            bot.pass_changes();
            // The modules are told as before: the dialogs in the order of
            // what happened to them, then that the dialogs changed.
            assert_eq!(
                taken(&calls),
                [
                    "web: dialog 1 began",
                    "web: dialog 2 began",
                    "web: dialog 3 began",
                    "web: dialog 3 closed",
                    "web: dialog 2 closed",
                    "web: dialogs"
                ]
            );
            bot.pass_changes();
            assert_eq!(taken(&calls), [] as [&str; 0]);
        }

        #[test]
        fn a_modules_event_comes_back_to_it_and_its_request_is_carried_out() {
            let (mut bot, calls, answers) = spied(full(), &[Interface::Xmpp, Interface::Web]);
            let event = Event::Module {
                from: Interface::Web,
                event: Box::new("status"),
            };
            assert!(matches!(bot.handle(event), Flow::Continue));
            // Only the module it came from, which is told once the bot
            // has dealt with its request.
            assert_eq!(taken(&calls), ["web: event status, 0 waiting", "web: answered"]);
            let answer = answers.borrow_mut().take().unwrap().try_recv().unwrap();
            assert!(matches!(answer, Response::Ok(Some(text)) if text.starts_with("connected: no\navatar: ")));
            // A request to stop is the bot's to follow.
            let shutdown = Event::Module {
                from: Interface::Xmpp,
                event: Box::new("shutdown"),
            };
            assert!(matches!(bot.handle(shutdown), Flow::Exit(EXIT_OK)));
            assert_eq!(taken(&calls), ["xmpp: event shutdown, 0 waiting", "xmpp: answered"]);
            // An event of a module the bot does not have is dropped.
            let (mut alone, calls, _) = spied(full(), &[Interface::Xmpp]);
            let stray = Event::Module {
                from: Interface::Web,
                event: Box::new("status"),
            };
            assert!(matches!(alone.handle(stray), Flow::Continue));
            assert_eq!(taken(&calls), [] as [&str; 0]);
        }

        #[test]
        fn a_modules_request_is_carried_out_as_its_interface() {
            // Only `web` may pay: the status tells the balance to it alone.
            let config = Config {
                payments: Some(unlimited(&[Interface::Web])),
                ..full()
            };
            let (mut bot, _, answers) = spied(config, &[Interface::Xmpp, Interface::Web]);
            bot.start_payments(&txlog::ReadBack::default(), wall_clock());
            let mut status = |from: Interface| {
                let event = Event::Module {
                    from,
                    event: Box::new("status"),
                };
                assert!(matches!(bot.handle(event), Flow::Continue));
                match answers.borrow_mut().take().unwrap().try_recv().unwrap() {
                    Response::Ok(Some(text)) => text,
                    other => panic!("{other:?}"),
                }
            };
            assert!(status(Interface::Web).contains("\nbalance: "));
            assert!(!status(Interface::Xmpp).contains("\nbalance: "));
        }

        #[test]
        fn xmpp_commands_are_the_gateways_to_answer() {
            let (mut bot, calls, _) = spied(full(), &[Interface::Web, Interface::Xmpp]);
            assert_eq!(ok(&mut bot, "xmpp\tstatus"), "the gateway's answer");
            assert_eq!(taken(&calls), ["xmpp: xmpp Status"]);
            // No module answers: there is no gateway.
            let (mut bot, calls, _) = spied(full(), &[Interface::Web]);
            assert!(refused(&mut bot, "xmpp\tstatus").contains("`[xmpp]`"));
            assert!(refused(&mut bot, "xmpp\tenable\tgroups").contains("`[xmpp]`"));
            assert_eq!(taken(&calls), [] as [&str; 0]);
        }

        #[test]
        fn modules_start_take_their_turns_and_stop() {
            let (mut bot, calls, _) = spied(full(), &[Interface::Xmpp, Interface::Web]);
            bot.start_modules();
            assert_eq!(taken(&calls), ["xmpp: start", "web: start"]);
            bot.turn_modules();
            assert_eq!(
                taken(&calls),
                ["xmpp: turn in None, stopping false", "web: turn in None, stopping false"]
            );
            // On its way out, the bot says so.
            assert!(matches!(bot.handle(Event::Signal), Flow::Exit(EXIT_OK)));
            bot.turn_modules();
            assert_eq!(
                taken(&calls),
                ["xmpp: turn in None, stopping true", "web: turn in None, stopping true"]
            );
            bot.stop_modules();
            assert_eq!(taken(&calls), ["xmpp: stop", "web: stop"]);
            // The modules are back in the bot after every call.
            assert_eq!(bot.modules.len(), 2);
        }
    }

    // --------------------------------------------------------- payments

    mod payments {
        use super::*;
        use commands::testing::{Call, FakeGrid};
        use udp::messages::{TransactionInfo, TRANSACTION_GIFT};

        const JANE: Uuid = Uuid::from_bytes([0x71; 16]);

        fn janes_names() -> (Uuid, names::Names) {
            let names = names::Names {
                legacy: "Jane Doe".into(),
                display: "JD".into(),
            };
            (JANE, names)
        }

        /// A temporary directory of this test's own.
        fn temp_dir(name: &str) -> std::path::PathBuf {
            let dir = std::env::temp_dir().join(format!("rslbot-pay-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        /// A bot with `table` as its `[payments]` table, unlimited, on a
        /// simulator that takes everything.
        fn paying(may: &[Interface]) -> Bot {
            let mut bot = bot(Config {
                payments: Some(unlimited(may)),
                ..full()
            });
            bot.start_payments(&txlog::ReadBack::default(), wall_clock());
            bot.grid = Some(FakeGrid::default());
            bot
        }

        fn calls(bot: &mut Bot) -> Vec<Call> {
            std::mem::take(&mut bot.grid.as_mut().unwrap().calls)
        }

        /// Hands the bot a command through `via`; the receiver of its answer.
        fn through(bot: &mut Bot, via: Interface, own: bool, line: &str) -> Receiver<Response> {
            let (reply, answer) = mpsc::channel();
            let request = Request::decode(line.as_bytes()).unwrap();
            assert!(matches!(bot.control_as(request, reply, own, via, Instant::now()), Flow::Continue));
            answer
        }

        fn pay_jane(bot: &mut Bot, via: Interface) -> Receiver<Response> {
            let answer = through(bot, via, false, &format!("pay\t10\tavatar\t{JANE}"));
            let (id, names) = janes_names();
            bot.names_resolved(vec![(id, names)], Vec::new(), Instant::now());
            answer
        }

        fn paid(bot: &mut Bot) -> bool {
            calls(bot).iter().any(|call| matches!(call, Call::Pay(..)))
        }

        fn error(answer: &Receiver<Response>) -> String {
            match answer.try_recv() {
                Ok(Response::Error(reason)) => reason,
                other => panic!("expected an error, got {other:?}"),
            }
        }

        fn report(bot: &mut Bot, balance: i32, info: Option<TransactionInfo>) {
            hear(
                bot,
                SessionEvent::Money {
                    transaction: Uuid::nil(),
                    balance,
                    success: true,
                    description: String::new(),
                    info,
                },
            );
        }

        // ------------------------------------------------------ the gate

        #[test]
        fn without_the_table_nothing_is_paid() {
            let mut bot = bot(full());
            bot.grid = Some(FakeGrid::default());
            for line in ["pay\t10\tavatar\tJane Doe", "prices\tx", "payees"] {
                for via in Interface::ALL {
                    let reason = error(&through(&mut bot, via, false, line));
                    assert!(reason.contains("[payments]"), "{line} via {via}: {reason}");
                }
            }
            assert_eq!(calls(&mut bot), []);
            assert!(!bot.status(Interface::Ctl).contains("balance"));
        }

        #[test]
        fn only_the_interfaces_perms_lists_pay() {
            let mut bot = paying(&[Interface::Ctl]);
            let reason = error(&through(&mut bot, Interface::Web, false, "pay\t10\tavatar\tJane Doe"));
            assert!(reason.contains("`web`"), "{reason}");
            let reason = error(&through(&mut bot, Interface::Xmpp, false, "payees"));
            assert!(reason.contains("`xmpp`"), "{reason}");
            assert_eq!(calls(&mut bot), []);
            pay_jane(&mut bot, Interface::Ctl);
            assert_eq!(calls(&mut bot), [Call::Pay(JANE, 10, TRANSACTION_GIFT, String::new())]);
        }

        #[test]
        fn a_spawned_payment_is_held_to_the_interface_it_came_through() {
            // Scenario "The interface it came through" of "Spawn prefix".
            let mut bot = paying(&[Interface::Xmpp]);
            let alone = error(&through(&mut bot, Interface::Ctl, false, "pay\t10\tavatar\tJane Doe"));
            let spawned = error(&through(&mut bot, Interface::Ctl, false, "spawn\tpay\t10\tavatar\tJane Doe"));
            assert_eq!(spawned, alone);
            assert!(spawned.contains("`ctl`"), "{spawned}");
            assert_eq!(calls(&mut bot), []);
        }

        #[test]
        fn a_spawned_payment_is_answered_as_the_payment_once_it_waits() {
            // Scenarios of "Answer of a spawned command" for a payment.
            let mut bot = paying(&[Interface::Ctl]);
            let own = bot.grid_mut().own;
            // Refused in the call that gives it: its refusal.
            let refused = error(&through(&mut bot, Interface::Ctl, false, &format!("spawn\tpay\t10\tavatar\t{own}")));
            assert_eq!(refused, "the avatar cannot pay itself");
            // A name the grid is asked for: `spawned`, and paid once found.
            let answer = through(&mut bot, Interface::Ctl, false, "spawn\tpay\t10\tavatar\tJane Doe");
            assert_eq!(answer.try_recv(), Ok(Response::Ok(Some("spawned".to_string()))));
            let [Call::Find(query, _)] = calls(&mut bot)[..] else {
                panic!("a lookup")
            };
            bot.avatars_found(query, &[(JANE, "Jane Doe".to_string())], Instant::now());
            assert_eq!(calls(&mut bot), [Call::Pay(JANE, 10, TRANSACTION_GIFT, String::new())]);
        }

        #[test]
        fn a_spawned_touch_that_looks_first_touches_when_its_object_is_described() {
            use russel_protocol::session::{Placement, Thing};
            let mut bot = paying(&[Interface::Ctl]);
            // No inventory service: the door's UUID is no item to wait for.
            bot.grid_mut().no_inventory = true;
            let door = Uuid::from_bytes([0x61; 16]);
            let collar = crate::rlv::Who::Object(Uuid::from_bytes([0xC0; 16]));
            bot.grid_mut().kept.set(collar, "Collar", "touchattach", None);
            let answer = through(&mut bot, Interface::Ctl, false, &format!("spawn\ttouch\t{door}"));
            assert_eq!(answer.try_recv(), Ok(Response::Ok(Some("spawned".to_string()))));
            assert_eq!(calls(&mut bot), [Call::LookFor(door)]);
            let thing = Thing {
                placement: Placement::InWorld,
                prims: vec![door],
                distance: Some(3.0),
            };
            bot.grid_mut().things.push((door, thing));
            bot.looked_for(door, true, Instant::now());
            assert_eq!(calls(&mut bot), [Call::Touch(door)]);
        }

        #[test]
        fn a_spawned_accept_is_answered_with_its_refusal_or_spawned_and_accepts_when_its_folder_comes() {
            // Scenarios of "Answer of a spawned command" for `accept`.
            let mut bot = paying(&[Interface::Ctl]);
            // Refused in the call that gives it: its refusal.
            let refused = error(&through(&mut bot, Interface::Ctl, false, "spawn\taccept\tinventory"));
            assert_eq!(refused, "no request of kind `inventory` waits");
            hear(
                &mut bot,
                SessionEvent::TeleportOffer {
                    from: jane2(),
                    name: "Jane Doe".to_string(),
                    lure: Uuid::from_bytes([0x4C; 16]),
                    text: String::new(),
                },
            );
            bot.grid_mut()
                .kept
                .set(crate::rlv::Who::Object(Uuid::from_bytes([0xC0; 16])), "Collar", "tplure", None);
            let refused = error(&through(&mut bot, Interface::Ctl, false, "spawn\taccept\ttp"));
            assert!(refused.starts_with("refused by RLV: tplure, held by "), "{refused}");
            assert_eq!(calls(&mut bot), []);
            // An offer that waits: `spawned`, and accepted once its folder comes.
            hear(&mut bot, notecard_from_jane(0x51));
            let answer = through(&mut bot, Interface::Ctl, false, "spawn\taccept\tinventory");
            assert_eq!(answer.try_recv(), Ok(Response::Ok(Some("spawned".to_string()))));
            let jobs = std::mem::take(&mut bot.grid_mut().jobs);
            let [(id, _, inventory::What::SystemFolder(inventory::ASSET_NOTECARD))] = jobs[..] else {
                panic!("the look for the notecards folder, got {jobs:?}")
            };
            assert_eq!(calls(&mut bot), []);
            let notecards = Uuid::from_bytes([0x70; 16]);
            inventory_answered(&mut bot, id, Ok(inventory::Outcome::Folder(notecards)));
            assert_eq!(
                calls(&mut bot),
                [Call::AcceptInventory(jane2(), false, Uuid::from_bytes([0x51; 16]), notecards)]
            );
        }

        #[test]
        fn paying_over_xmpp_only() {
            let mut bot = paying(&[Interface::Xmpp]);
            pay_jane(&mut bot, Interface::Xmpp);
            assert!(paid(&mut bot));
            report(&mut bot, 990, Some(gift(10)));
            assert!(error(&through(&mut bot, Interface::Ctl, false, "pay\t10\tavatar\tJane Doe")).contains("`ctl`"));
        }

        /// Hands the bot `line` as a command of the handler `refund`.
        fn as_handler(bot: &mut Bot, line: &str) -> Receiver<Response> {
            let (reply, answer) = mpsc::channel();
            let job = Job {
                handler: "refund".to_string(),
                request: Request::decode(line.as_bytes()).unwrap(),
                reply,
                standing: Standing::Held,
            };
            bot.carry_out_job(job, Instant::now());
            answer
        }

        #[test]
        fn a_handler_pays_as_handler() {
            let line = format!("pay\t10\tavatar\t{JANE}");
            let mut ctl = paying(&[Interface::Ctl]);
            let reason = error(&as_handler(&mut ctl, &line));
            assert!(reason.contains("`handler`"), "{reason}");
            assert_eq!(calls(&mut ctl), []);
            let mut handler = paying(&[Interface::Handler]);
            as_handler(&mut handler, &line);
            let (id, names) = janes_names();
            handler.names_resolved(vec![(id, names)], Vec::new(), Instant::now());
            assert_eq!(calls(&mut handler), [Call::Pay(JANE, 10, TRANSACTION_GIFT, String::new())]);
            report(&mut handler, 990, Some(gift(10)));
            let reason = error(&through(&mut handler, Interface::Ctl, false, &line));
            assert!(reason.contains("`ctl`"), "{reason}");
        }

        #[test]
        fn nobody_listed_is_as_without_the_table() {
            let mut bot = paying(&[]);
            for via in Interface::ALL {
                assert!(error(&through(&mut bot, via, false, "pay\t10\tavatar\tJane Doe")).contains("not enabled"));
            }
            assert!(!bot.status(Interface::Ctl).contains("limit"));
        }

        #[test]
        fn the_startup_script_pays_as_ctl() {
            let script = format!("pay 10 avatar {JANE}\n");
            let mut ctl = scripted(
                Config {
                    payments: Some(unlimited(&[Interface::Ctl])),
                    ..full()
                },
                &script,
            );
            ctl.grid = Some(FakeGrid::default());
            found_in_place(&mut ctl);
            assert_eq!(ctl.startup_rest(), Ok(true));
            let (id, names) = janes_names();
            ctl.names_resolved(vec![(id, names)], Vec::new(), Instant::now());
            assert!(paid(&mut ctl));
            // With only `web` in `perms` the line is refused, and the
            // script stops there.
            let mut web = scripted(
                Config {
                    payments: Some(unlimited(&[Interface::Web])),
                    ..full()
                },
                &script,
            );
            web.grid = Some(FakeGrid::default());
            found_in_place(&mut web);
            assert_eq!(web.startup_rest(), Ok(true));
            assert!(!paid(&mut web));
            assert!(script_is_over(&web));
        }

        #[test]
        fn an_override_is_not_used_up_by_payments() {
            let mut bot = paying(&[Interface::Ctl]);
            ok(&mut bot, "rlv\tmode\ton");
            ok(&mut bot, "rlv\tmode\toverride");
            through(&mut bot, Interface::Ctl, false, "prices\t11111111-2222-3333-4444-555555555555");
            through(&mut bot, Interface::Ctl, false, "payees");
            assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
        }

        #[test]
        fn the_interface_travels_with_the_command() {
            // A probe: `status` shows the money lines only to an
            // interface that may pay, and each way in is its interface.
            let mut bot = paying(&[Interface::Web]);
            let status = |bot: &mut Bot, via| match through(bot, via, false, "status").try_recv() {
                Ok(Response::Ok(Some(text))) => text,
                other => panic!("{other:?}"),
            };
            assert!(!status(&mut bot, Interface::Ctl).contains("limit"));
            assert!(!status(&mut bot, Interface::Xmpp).contains("limit"));
            assert!(status(&mut bot, Interface::Web).ends_with("balance: unknown\nlimit: unlimited"));
            // The control socket and the script use `control`, which is
            // `ctl`.
            assert!(!ok(&mut bot, "status").contains("limit"));
        }

        // --------------------------------------------------------- status

        fn gift(amount: i32) -> TransactionInfo {
            TransactionInfo {
                kind: TRANSACTION_GIFT,
                source: Uuid::nil(),
                source_group: false,
                dest: JANE,
                dest_group: false,
                amount,
                item: String::new(),
            }
        }

        #[test]
        fn status_lines() {
            let mut bot = bot(Config {
                logs: transactions_at(temp_dir("status").join("tx.tsv")),
                payments: Some(crate::payments::PaymentsConfig {
                    limit: Some(1000),
                    ..unlimited(&[Interface::Ctl])
                }),
                ..full()
            });
            bot.start_payments(&txlog::ReadBack::default(), wall_clock());
            let status = ok(&mut bot, "status");
            assert_eq!(status.lines().nth(1), Some("avatar: Sit Bot"));
            assert!(status.ends_with("mode: holding\nbalance: unknown\nlimit: L$1000"), "{status}");
            report(&mut bot, 1200, None);
            assert!(ok(&mut bot, "status").ends_with("balance: L$1200\nlimit: L$1000"));
            // A payment received changes it without asking.
            let received = TransactionInfo {
                source: JANE,
                dest: Uuid::nil(),
                ..gift(50)
            };
            report(&mut bot, 1250, Some(received));
            assert!(ok(&mut bot, "status").contains("balance: L$1250"));
        }

        #[test]
        fn status_says_when_rlv_holds_back_descriptions() {
            let mut bot = paying(&[Interface::Ctl]);
            assert!(!ok(&mut bot, "status").contains("pay description"));
            ok(&mut bot, "rlv\tmode\ton");
            ok(&mut bot, "rlv\tcmd\t@sendim=n");
            assert!(ok(&mut bot, "status").ends_with("limit: unlimited\npay description: blocked by RLV"));
            // Not for an interface that may not pay, and not while RLV is off.
            assert!(!bot.status(Interface::Web).contains("pay description"));
            ok(&mut bot, "rlv\tmode\toff");
            assert!(!ok(&mut bot, "status").contains("pay description"));
        }

        #[test]
        fn a_single_word_user_is_named_as_resident() {
            let mut bot = bot(config::testing::account("sitbot", "x"));
            assert_eq!(ok(&mut bot, "status").lines().nth(1), Some("avatar: sitbot Resident"));
        }

        #[test]
        fn the_readmes_status_example_is_what_the_bot_prints() {
            let held = Placement {
                location: Some(at("Target", 130.0, 128.0, 25.9)),
                sit: SitState::Object(object()),
            };
            let here = Whereabouts {
                region: "Target",
                position: Some([130.0, 128.0, 25.9]),
                seat: sat(object(), None),
                seat_name: Some("Park Bench"),
            };
            let mut ledger = Ledger::new(Some(1000), Some(Duration::from_secs(7 * 86_400)));
            let paid = 1_796_126_400; // 2026-12-01T12:00:00Z
            ledger.reserve(250, paid).unwrap();
            let money = (Some(1200), crate::payments::limit_text(&ledger, paid + 60), false);
            let text = status_answer("Sit Bot", &status_text(Some(here), &held, false), Some(money));
            assert!(include_str!("../../../README.md").contains(&format!("```\n{text}\n```")), "{text}");
        }

        #[test]
        fn status_answer_puts_the_avatar_second_and_money_last() {
            assert_eq!(
                status_answer("Sit Bot", "connected: no\npersist: unknown stand\nmode: holding", None),
                "connected: no\navatar: Sit Bot\npersist: unknown stand\nmode: holding"
            );
            assert_eq!(
                status_answer(
                    "Sit Bot",
                    "connected: no\nmode: manual",
                    Some((Some(5), "L$750 (renews to L$1000 on 2026-12-08T12:00:00Z)".into(), false))
                ),
                "connected: no\navatar: Sit Bot\nmode: manual\nbalance: L$5\nlimit: L$750 (renews to L$1000 on 2026-12-08T12:00:00Z)"
            );
        }

        #[test]
        fn the_balance_is_asked_for_once_after_each_login_with_the_table_only() {
            let mut with = paying(&[]);
            assert!(!with.balance_asked);
            // Without a session there is nothing to ask.
            with.ask_balance(Instant::now());
            assert!(!with.balance_asked);
            let mut without = bot(full());
            without.ask_balance(Instant::now());
            assert!(!without.balance_asked);
        }

        #[test]
        fn balance_changes_reach_the_pages_status() {
            let mut bot = paying(&[Interface::Web]);
            let before = bot.status(Interface::Web);
            report(&mut bot, 1250, None);
            let after = bot.status(Interface::Web);
            assert_ne!(before, after);
            assert!(after.ends_with("balance: L$1250\nlimit: unlimited"));
        }

        // ------------------------------------------------ the limit at startup

        fn row(time: u64, kind: txlog::Kind, amount: u64, counted: u64) -> txlog::Transaction {
            txlog::Transaction {
                time,
                kind,
                amount,
                balance: None,
                counted,
                code: TRANSACTION_GIFT,
                party: Some(JANE),
                party_group: false,
                avatar_name: "Jane Doe".into(),
                display_name: String::new(),
                object_name: String::new(),
                object: None,
                text: String::new(),
            }
        }

        /// A limit of L$1000, which `ctl` and `web` may pay from, kept
        /// in a transactions file in `dir`; renewed every `renew`.
        fn limited(renew: Option<Duration>, dir: &Path) -> Config {
            Config {
                logs: transactions_at(dir.join("tx.tsv")),
                payments: Some(crate::payments::PaymentsConfig {
                    limit: Some(1000),
                    renew,
                    ..unlimited(&[Interface::Ctl, Interface::Web])
                }),
                ..full()
            }
        }

        #[test]
        fn the_limit_is_restored_from_the_file() {
            let dir = temp_dir("restore");
            let now = wall_clock();
            let rows = [
                row(now - 3600, txlog::Kind::Paid, 900, 900),
                row(now - 60, txlog::Kind::Received, 50, 0),
                row(now - 50, txlog::Kind::Paid, 40, 0),
                row(now - 40, txlog::Kind::Failed, 70, 0),
                row(now - 30, txlog::Kind::Spent, 80, 0),
            ];
            let text: String = std::iter::once(txlog::header()).chain(rows.iter().map(|r| r.row())).collect();
            let config = limited(None, &dir);
            std::fs::write(&config.logs.transactions.as_ref().unwrap().path, text).unwrap();
            let (_, back) = open_logs(&config).unwrap();
            assert_eq!(back.rows.len(), 5);
            let mut bot = bot(config);
            bot.start_payments(&back, now);
            assert!(ok(&mut bot, "status").ends_with("limit: L$100"));
            bot.grid = Some(FakeGrid::default());
            report(&mut bot, 10_000, None);
            let answer = through(&mut bot, Interface::Ctl, false, &format!("pay\t101\tavatar\t{JANE}"));
            let (id, names) = janes_names();
            bot.names_resolved(vec![(id, names)], Vec::new(), Instant::now());
            assert!(error(&answer).contains("L$100"));
            std::fs::remove_dir_all(dir).unwrap();
        }

        #[test]
        fn a_restart_keeps_what_was_paid() {
            let dir = temp_dir("restart");
            let config = limited(None, &dir);
            let (logs, back) = open_logs(&config).unwrap();
            let (events, _incoming) = mpsc::channel();
            let mut first = Bot::new(config.clone(), logs, events, Vec::new(), Vec::new());
            first.start_payments(&back, wall_clock());
            first.grid = Some(FakeGrid::default());
            let answer = through(&mut first, Interface::Ctl, false, &format!("pay\t900\tavatar\t{JANE}"));
            let (id, names) = janes_names();
            first.names_resolved(vec![(id, names)], Vec::new(), Instant::now());
            let own = first.inventory.agent;
            report(&mut first, 100, Some(TransactionInfo { source: own, ..gift(900) }));
            assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
            // The record waits a moment for its names, and is written on the
            // way out at the latest.
            first.flush_messages();
            drop(first);
            let (logs, back) = open_logs(&config).unwrap();
            assert_eq!(back.rows.len(), 1);
            let (events, _incoming) = mpsc::channel();
            let mut second = Bot::new(config, logs, events, Vec::new(), Vec::new());
            second.start_payments(&back, wall_clock());
            assert!(ok(&mut second, "status").ends_with("limit: L$100"));
            std::fs::remove_dir_all(dir).unwrap();
        }

        #[test]
        fn the_start_line_of_payments() {
            let dir = temp_dir("start");
            let now = 1_796_126_400; // 2026-12-01T12:00:00Z
            let config = limited(Some(Duration::from_secs(7 * 86_400)), &dir);
            let back = txlog::ReadBack {
                rows: vec![row(now - 86_400, txlog::Kind::Paid, 250, 250)],
                skipped: 0,
            };
            let (ledger, lines) = payments_start(&config, &back, now);
            assert_eq!(ledger.left(now), Some(750));
            assert_eq!(
                lines,
                ["payments: `ctl` and `web` may pay, with a limit of L$1000 every 7d, \
                  L$750 (renews to L$1000 on 2026-12-07T12:00:00Z) left"]
            );
            assert_eq!(payments_start(&full(), &back, now).1, Vec::<String>::new());
            std::fs::remove_dir_all(dir).unwrap();
        }

        #[test]
        fn handlers_without_a_limit_are_warned_of() {
            let back = txlog::ReadBack::default();
            let now = 1_796_126_400;
            let config = |limit: Option<u32>| Config {
                payments: Some(crate::payments::PaymentsConfig {
                    limit,
                    ..unlimited(&[Interface::Ctl, Interface::Handler])
                }),
                ..full()
            };
            let lines = payments_start(&config(None), &back, now).1;
            assert_eq!(lines.len(), 2, "{lines:?}");
            assert!(
                lines[0].starts_with("payments: `ctl` and `handler` may pay, with no limit"),
                "{lines:?}"
            );
            assert!(lines[1].contains("`handler`") && lines[1].contains("payments.limit"), "{lines:?}");
            let lines = payments_start(&config(Some(1000)), &back, now).1;
            assert_eq!(lines.len(), 1, "{lines:?}");
            let ctl_only = Config {
                payments: Some(unlimited(&[Interface::Ctl])),
                ..full()
            };
            assert_eq!(payments_start(&ctl_only, &back, now).1.len(), 1);
        }

        // ---------------------------------------------- the record of the limit

        fn read_only(path: &Path, on: bool) {
            let mut permissions = std::fs::metadata(path).unwrap().permissions();
            permissions.set_readonly(on);
            std::fs::set_permissions(path, permissions).unwrap();
        }

        #[test]
        fn disk_full_and_room_again() {
            let dir = temp_dir("full");
            let config = limited(None, &dir);
            let path = config.logs.transactions.as_ref().unwrap().path.clone();
            let (logs, back) = open_logs(&config).unwrap();
            let (events, _incoming) = mpsc::channel();
            let mut bot = Bot::new(config, logs, events, Vec::new(), Vec::new());
            bot.start_payments(&back, wall_clock());
            bot.grid = Some(FakeGrid::default());
            report(&mut bot, 10_000, None);
            read_only(&path, true);
            if std::fs::OpenOptions::new().append(true).open(&path).is_ok() {
                // Root writes whatever the permissions say.
                read_only(&path, false);
                return;
            }
            let answer = pay_jane(&mut bot, Interface::Ctl);
            assert!(paid(&mut bot));
            let own = bot.inventory.agent;
            report(&mut bot, 9990, Some(TransactionInfo { source: own, ..gift(10) }));
            assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
            bot.flush_messages();
            // The row could not be written: the next payment that counts is
            // refused, naming the file.
            let reason = error(&pay_jane(&mut bot, Interface::Ctl));
            assert!(reason.contains(&path.display().to_string()), "{reason}");
            assert!(!paid(&mut bot));
            // Room again: the waiting row goes first, then the payment.
            read_only(&path, false);
            pay_jane(&mut bot, Interface::Ctl);
            assert!(paid(&mut bot));
            assert_eq!(txlog::read(&path).unwrap().rows.len(), 1);
            std::fs::remove_dir_all(dir).unwrap();
        }

        #[test]
        fn a_payment_that_waits_is_recorded_when_the_bot_stops() {
            let dir = temp_dir("stop");
            let config = limited(None, &dir);
            let path = config.logs.transactions.as_ref().unwrap().path.clone();
            let (logs, back) = open_logs(&config).unwrap();
            let (events, _incoming) = mpsc::channel();
            let mut bot = Bot::new(config, logs, events, Vec::new(), Vec::new());
            bot.start_payments(&back, wall_clock());
            bot.grid = Some(FakeGrid::default());
            pay_jane(&mut bot, Interface::Ctl);
            assert!(paid(&mut bot));
            bot.flush_messages();
            let rows = txlog::read(&path).unwrap().rows;
            assert_eq!((rows.len(), rows[0].kind, rows[0].counted), (1, txlog::Kind::Unconfirmed, 10));
            std::fs::remove_dir_all(dir).unwrap();
        }

        // ---------------------------------------------------- money events

        use crate::handler::testing::{recording, Recording};
        use std::cell::RefCell;
        use std::rc::Rc;

        const MONEY: [&str; 5] = ["money:received", "money:spent", "money:paid", "money:failed", "money:unconfirmed"];

        type Kept = Rc<RefCell<Vec<txlog::Transaction>>>;

        /// A module that keeps the transactions it is handed.
        struct Keeper(Kept);

        impl Module for Keeper {
            fn interface(&self) -> Interface {
                Interface::Web
            }

            fn transaction(&mut self, transaction: &txlog::Transaction) {
                self.0.borrow_mut().push(transaction.clone());
            }

            fn event(&mut self, _event: Box<dyn std::any::Any + Send>, _view: &dyn crate::module::View) -> Option<crate::module::Asked> {
                None
            }

            fn as_any(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }

        /// A bot on a simulator that takes everything, with a transactions
        /// file in a directory of the test's own that holds `rows` at the
        /// start, a module that keeps what it is handed, and a recording
        /// handler for the five `money` events.
        struct Watched {
            bot: Bot,
            got: Recording,
            kept: Kept,
            path: std::path::PathBuf,
            dir: std::path::PathBuf,
        }

        impl Watched {
            fn new(name: &str, payments: Option<crate::payments::PaymentsConfig>, rows: &[txlog::Transaction]) -> Watched {
                let dir = temp_dir(&format!("money-{name}"));
                let path = dir.join("tx.tsv");
                let config = Config {
                    logs: transactions_at(path.clone()),
                    payments,
                    ..full()
                };
                if !rows.is_empty() {
                    let text: String = std::iter::once(txlog::header()).chain(rows.iter().map(|r| r.row())).collect();
                    std::fs::write(&path, text).unwrap();
                }
                let (logs, back) = open_logs(&config).unwrap();
                let (handler, got) = recording("recorder", &MONEY);
                let kept = Kept::default();
                let (events, _incoming) = mpsc::channel();
                let modules: Vec<Box<dyn Module>> = vec![Box::new(Keeper(kept.clone()))];
                let mut bot = Bot::new(config, logs, events, modules, vec![handler]);
                bot.start_payments(&back, wall_clock());
                bot.grid = Some(FakeGrid::default());
                // As after a login: a report names the avatar by its UUID.
                bot.inventory.agent = Uuid::from_bytes([0xA1; 16]);
                Watched { bot, got, kept, path, dir }
            }

            fn paying(name: &str) -> Watched {
                Watched::new(name, Some(unlimited(&[Interface::Ctl])), &[])
            }

            /// The `money` events the handler was handed since the last
            /// look.
            fn fired(&self) -> Vec<events::Money> {
                let money = |event| match event {
                    events::Event::Money(money) => money,
                    other => panic!("{other:?}"),
                };
                self.got.events().into_iter().map(money).collect()
            }

            fn names(&self) -> Vec<&'static str> {
                self.fired().into_iter().map(|money| events::Event::Money(money).name()).collect()
            }

            /// The bot's own avatar.
            fn own(&self) -> Uuid {
                self.bot.inventory.agent
            }

            /// The grid reports a transaction under this id.
            fn reported(&mut self, id: Uuid, balance: i32, success: bool, info: TransactionInfo) {
                let report = SessionEvent::Money {
                    transaction: id,
                    balance,
                    success,
                    description: if success { String::new() } else { "Insufficient funds".to_string() },
                    info: Some(info),
                };
                hear(&mut self.bot, report);
            }

            /// Jane pays the avatar `amount`.
            fn paid_by_jane(&mut self, amount: i32) {
                let info = TransactionInfo {
                    source: JANE,
                    dest: self.own(),
                    ..gift(amount)
                };
                self.reported(Uuid::nil(), 1000 + amount, true, info);
            }

            /// The grid reports the avatar's payment of `amount` to Jane.
            fn paid_to_jane(&mut self, amount: i32, success: bool) {
                let info = TransactionInfo {
                    source: self.own(),
                    ..gift(amount)
                };
                self.reported(Uuid::nil(), 990, success, info);
            }

            /// What is left is written, on the way out, and the rows the
            /// file has then.
            fn rows(&mut self) -> Vec<txlog::Transaction> {
                self.bot.flush_messages();
                txlog::read(&self.path).unwrap().rows
            }
        }

        impl Drop for Watched {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.dir);
            }
        }

        #[test]
        fn a_payment_received_fires_before_its_names_are_looked_up() {
            // Scenario "Payment received" of "Money events", and "Name not
            // known yet" of "Names of the other party".
            let mut watched = Watched::paying("received");
            watched.paid_by_jane(50);
            let fired = watched.fired();
            assert_eq!(fired.len(), 1, "{fired:?}");
            let money = &fired[0];
            assert_eq!(events::Event::Money(money.clone()).name(), "money:received");
            assert_eq!((money.amount, money.balance), (50, Some(1050)));
            let Some(events::Owner::Avatar(jane)) = &money.party else {
                panic!("{money:?}")
            };
            assert_eq!((jane.uuid, &jane.name, &jane.display_name), (JANE, &None, &None));
            // The record waits for the names; the modules have nothing yet.
            assert!(watched.kept.borrow().is_empty());
            assert_eq!(watched.bot.recorder.take_lookups(), [JANE]);
            let (id, names) = janes_names();
            watched.bot.names_resolved(vec![(id, names)], Vec::new(), Instant::now());
            watched.bot.service_messages();
            let kept = watched.kept.borrow().clone();
            assert_eq!(kept.len(), 1);
            assert_eq!((kept[0].avatar_name.as_str(), kept[0].display_name.as_str()), ("Jane Doe", "JD"));
            assert_eq!(watched.fired(), []);
            assert_eq!(watched.rows(), kept);
        }

        #[test]
        fn the_bots_payment_is_one_money_paid_after_its_answer() {
            // Scenario "The bot's payment" of "Money events" and of "Names
            // of the other party".
            let mut watched = Watched::paying("paid");
            let answer = pay_jane(&mut watched.bot, Interface::Ctl);
            assert!(paid(&mut watched.bot));
            assert_eq!(watched.fired(), []);
            watched.paid_to_jane(10, true);
            assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
            let fired = watched.fired();
            assert_eq!(fired.len(), 1, "{fired:?}");
            assert_eq!(fired[0].kind, txlog::Kind::Paid);
            let Some(events::Owner::Avatar(jane)) = &fired[0].party else {
                panic!("{fired:?}")
            };
            assert_eq!((jane.uuid, jane.name.as_deref()), (JANE, Some("Jane Doe")));
            assert_eq!(fired[0].object, None);
        }

        #[test]
        fn a_payment_the_grid_refuses_is_money_failed() {
            // Scenario "Refused by the grid".
            let mut watched = Watched::paying("failed");
            let answer = pay_jane(&mut watched.bot, Interface::Ctl);
            watched.paid_to_jane(10, false);
            assert!(error(&answer).contains("Insufficient funds"));
            assert_eq!(watched.names(), ["money:failed"]);
        }

        #[test]
        fn a_payment_confirmed_late_is_unconfirmed_and_then_spent() {
            // Scenario "Not confirmed, then confirmed late".
            let mut watched = Watched::paying("late");
            pay_jane(&mut watched.bot, Interface::Ctl);
            let later = Instant::now() + Duration::from_secs(16);
            watched.bot.pay_due(later);
            watched.bot.take_transactions(later);
            let fired = watched.fired();
            assert_eq!(fired.len(), 1, "{fired:?}");
            assert_eq!((fired[0].kind, fired[0].balance), (txlog::Kind::Unconfirmed, None));
            watched.paid_to_jane(10, true);
            assert_eq!(watched.names(), ["money:spent"]);
            let rows = watched.rows();
            let kinds: Vec<txlog::Kind> = rows.iter().map(|row| row.kind).collect();
            assert_eq!(kinds, [txlog::Kind::Unconfirmed, txlog::Kind::Spent]);
        }

        #[test]
        fn what_a_viewer_spends_is_money_spent() {
            // Scenario "Spent from a viewer".
            let mut watched = Watched::paying("viewer");
            let upload = TransactionInfo {
                kind: 1101,
                source: watched.own(),
                dest: Uuid::nil(),
                ..gift(10)
            };
            watched.reported(Uuid::nil(), 990, true, upload);
            let fired = watched.fired();
            assert_eq!(fired.len(), 1, "{fired:?}");
            assert_eq!((fired[0].kind, fired[0].amount, fired[0].code), (txlog::Kind::Spent, 10, 1101));
            assert_eq!(fired[0].party, None);
        }

        #[test]
        fn a_payment_is_an_event_without_the_payments_table() {
            // Scenario "Payments switched off".
            let mut watched = Watched::new("off", None, &[]);
            watched.paid_by_jane(50);
            assert_eq!(watched.names(), ["money:received"]);
            assert_eq!(watched.rows().len(), 1);
        }

        #[test]
        fn a_groups_fee_is_one_money_paid() {
            // Scenario "A group's fee" of "Money events", and "A group" of
            // "The other party of a transaction".
            let mut watched = Watched::paying("fee");
            in_builders(&mut watched.bot);
            let fishers = Uuid::from_bytes([0xF1; 16]);
            let answer = send(&mut watched.bot, &format!("group\tjoin\t{fishers}\t--pay\t250"));
            hear(
                &mut watched.bot,
                SessionEvent::GroupProfile(crate::groups::testing::profile(fishers, "Fishers", 250, true)),
            );
            let fee = TransactionInfo {
                kind: commands::TRANSACTION_GROUP_JOIN,
                source: watched.own(),
                dest: fishers,
                dest_group: true,
                ..gift(250)
            };
            watched.reported(Uuid::nil(), 750, true, fee);
            hear(
                &mut watched.bot,
                SessionEvent::Joined {
                    group: fishers,
                    success: true,
                },
            );
            let fired = watched.fired();
            assert_eq!(fired.len(), 1, "{fired:?}");
            assert_eq!((fired[0].kind, fired[0].code), (txlog::Kind::Paid, 1004));
            let Some(events::Owner::Group(group)) = &fired[0].party else {
                panic!("{fired:?}")
            };
            assert_eq!(group.uuid, fishers);
            // The fee of the operator's join.
            assert_eq!(fired[0].by, Some(events::SentBy::Operator));
            let rows = watched.rows();
            assert_eq!((rows.len(), rows[0].kind, rows[0].party), (1, txlog::Kind::Paid, Some(fishers)));
            drop(answer);
        }

        // -------------------------------------- whose payment a money event is

        fn with_handlers(name: &str) -> Watched {
            Watched::new(name, Some(unlimited(&[Interface::Ctl, Interface::Handler])), &[])
        }

        /// The handler `refund` pays Jane L$10, and the payment is sent.
        fn refund(watched: &mut Watched) -> Receiver<Response> {
            let answer = as_handler(&mut watched.bot, &format!("pay\t10\tavatar\t{JANE}"));
            let (id, names) = janes_names();
            watched.bot.names_resolved(vec![(id, names)], Vec::new(), Instant::now());
            assert!(paid(&mut watched.bot));
            answer
        }

        #[test]
        fn the_operators_payment_and_a_handlers() {
            // Scenarios "The operator's payment", "A handler's payment" and
            // "The operator's payments only".
            let mut watched = with_handlers("by-paid");
            let answer = pay_jane(&mut watched.bot, Interface::Ctl);
            watched.paid_to_jane(10, true);
            assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
            let answer = refund(&mut watched);
            watched.paid_to_jane(10, true);
            assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
            let fired = watched.fired();
            let by: Vec<(txlog::Kind, Option<events::SentBy>)> = fired.iter().map(|money| (money.kind, money.by)).collect();
            assert_eq!(
                by,
                [
                    (txlog::Kind::Paid, Some(events::SentBy::Operator)),
                    (txlog::Kind::Paid, Some(events::SentBy::Handler))
                ]
            );
            // The file and the modules have the rows they had before `by`.
            let rows = watched.rows();
            assert_eq!(rows.len(), 2);
            assert_eq!(rows, *watched.kept.borrow());
            assert!(rows.iter().all(|row| row.kind == txlog::Kind::Paid && row.party == Some(JANE)));
        }

        #[test]
        fn a_handlers_payment_that_fails() {
            let mut watched = with_handlers("by-failed");
            let answer = refund(&mut watched);
            watched.paid_to_jane(10, false);
            assert!(error(&answer).contains("Insufficient funds"));
            let fired = watched.fired();
            assert_eq!((fired[0].kind, fired[0].by), (txlog::Kind::Failed, Some(events::SentBy::Handler)));
        }

        #[test]
        fn money_that_came_in_is_by_nobody() {
            let mut watched = with_handlers("by-received");
            watched.paid_by_jane(50);
            let fired = watched.fired();
            assert_eq!((fired[0].kind, fired[0].by), (txlog::Kind::Received, None));
            let event = events::Event::Money(fired[0].clone());
            assert_eq!(event.record().at(&["by".to_string()]), events::Value::Absent);
        }

        #[test]
        fn a_handlers_payment_confirmed_late() {
            let mut watched = with_handlers("by-late");
            refund(&mut watched);
            let later = Instant::now() + Duration::from_secs(16);
            watched.bot.pay_due(later);
            watched.bot.take_transactions(later);
            watched.paid_to_jane(10, true);
            let fired = watched.fired();
            let by: Vec<(txlog::Kind, Option<events::SentBy>)> = fired.iter().map(|money| (money.kind, money.by)).collect();
            assert_eq!(
                by,
                [
                    (txlog::Kind::Unconfirmed, Some(events::SentBy::Handler)),
                    (txlog::Kind::Spent, None)
                ]
            );
        }

        #[test]
        fn a_failed_payment_of_a_viewer_is_by_nobody() {
            let mut watched = with_handlers("by-viewer");
            watched.paid_to_jane(10, false);
            let fired = watched.fired();
            assert_eq!(fired.len(), 1, "{fired:?}");
            assert_eq!((fired[0].kind, fired[0].by), (txlog::Kind::Failed, None));
        }

        #[test]
        fn a_balance_alone_fires_nothing() {
            // Scenario "Balance only" of "Transactions that fire no event".
            let mut watched = Watched::paying("balance");
            report(&mut watched.bot, 1200, None);
            assert_eq!(watched.fired(), []);
            assert_eq!(watched.rows(), []);
        }

        #[test]
        fn a_report_sent_twice_fires_once() {
            // Scenario "Reported twice".
            let mut watched = Watched::paying("twice");
            let id = Uuid::from_bytes([0x7A; 16]);
            let info = TransactionInfo {
                source: JANE,
                dest: watched.own(),
                ..gift(50)
            };
            watched.reported(id, 1050, true, info.clone());
            watched.reported(id, 1050, true, info);
            assert_eq!(watched.names(), ["money:received"]);
            assert_eq!(watched.rows().len(), 1);
        }

        #[test]
        fn a_payment_refused_before_it_is_sent_fires_nothing() {
            // Scenario "Refused before it was sent".
            let limited = crate::payments::PaymentsConfig {
                limit: Some(5),
                ..unlimited(&[Interface::Ctl])
            };
            let mut watched = Watched::new("refused", Some(limited), &[]);
            let reason = error(&pay_jane(&mut watched.bot, Interface::Ctl));
            assert!(reason.contains("L$5"), "{reason}");
            assert!(!paid(&mut watched.bot));
            assert_eq!(watched.fired(), []);
            assert_eq!(watched.rows(), []);
        }

        #[test]
        fn the_rows_of_the_file_fire_nothing() {
            // Scenario "Rows of the file".
            let hour_ago = row(wall_clock() - 3600, txlog::Kind::Received, 50, 0);
            let mut watched = Watched::new("rows", Some(unlimited(&[Interface::Ctl])), std::slice::from_ref(&hour_ago));
            pass(&mut watched.bot, Instant::now());
            watched.bot.service_messages();
            assert_eq!(watched.fired(), []);
            assert!(watched.kept.borrow().is_empty());
            assert_eq!(watched.rows(), [hour_ago]);
        }

        #[test]
        fn a_payment_recorded_on_the_way_out_fires_nothing() {
            // Scenario "Stopped while a payment waits".
            let mut watched = Watched::paying("stop");
            pay_jane(&mut watched.bot, Interface::Ctl);
            assert!(paid(&mut watched.bot));
            let rows = watched.rows();
            assert_eq!((rows.len(), rows[0].kind), (1, txlog::Kind::Unconfirmed));
            assert_eq!(watched.fired(), []);
            // The module has it as it had it before.
            assert_eq!(*watched.kept.borrow(), rows);
        }

        #[test]
        fn a_line_of_group_chat_on_the_way_out_fires_nothing_either() {
            let mut watched = Watched::paying("group-out");
            let builders = in_builders(&mut watched.bot);
            watched.got.want(&["group:chat"]);
            // A line the commands took and the bot has not.
            let grid = watched.bot.grid.as_mut();
            watched.bot.commands.group_line(builders, JANE, "Jane Doe", "bye", grid);
            watched.bot.flush_messages();
            assert_eq!(watched.got.events(), []);
            let records = watched.bot.recorder.flush_all(Instant::now());
            assert!(records.is_empty(), "written on the way out: {records:?}");
        }

        #[test]
        fn the_money_event_comes_before_the_group_messages_of_its_turn() {
            let mut watched = Watched::paying("order");
            let builders = in_builders(&mut watched.bot);
            let mut wanted = MONEY.to_vec();
            wanted.push("group:chat");
            watched.got.want(&wanted);
            // The line is taken with the payment that follows it.
            let grid = watched.bot.grid.as_mut();
            watched.bot.commands.group_line(builders, JANE, "Jane Doe", "hi", grid);
            watched.paid_by_jane(5);
            let names: Vec<&str> = watched.got.events().iter().map(events::Event::name).collect();
            assert_eq!(names, ["money:received", "group:chat"]);
        }

        #[test]
        fn the_file_and_the_modules_have_what_the_events_had() {
            // The transactions file and what a module is handed are as they
            // were before the events: one row for each event, in order,
            // with the names the lookup found.
            let mut watched = Watched::paying("same");
            watched.paid_by_jane(50);
            pay_jane(&mut watched.bot, Interface::Ctl);
            watched.paid_to_jane(10, true);
            let names = watched.names();
            assert_eq!(names, ["money:received", "money:paid"]);
            let rows = watched.rows();
            assert_eq!(*watched.kept.borrow(), rows);
            let kinds: Vec<&str> = rows.iter().map(|row| row.kind.name()).collect();
            assert_eq!(kinds, ["received", "paid"]);
            for row in &rows {
                assert_eq!(
                    (row.party, row.avatar_name.as_str(), row.display_name.as_str()),
                    (Some(JANE), "Jane Doe", "JD")
                );
            }
            assert_eq!((rows[0].counted, rows[1].counted), (0, 10));
        }
    }

    // ------------------------------------------------------ dialog events

    mod dialog_events {
        use super::*;
        use crate::control::DialogRequest;
        use crate::dialogs::testing::{menu, text_box, JANE, VENDOR};

        const DIALOGS: [&str; 4] = ["dialog:buttons", "dialog:text", "dialog_closed:answered", "dialog_closed:ignored"];
        const COLOURS: [&str; 3] = ["Red", "Green", "Blue"];

        /// What the handler was handed since the last look: each event's
        /// name and dialog's number, and of a closed one what was sent
        /// and whose command it was.
        fn told(got: &Recording) -> Vec<String> {
            let line = |event: &events::Event| match event {
                events::Event::Dialog(shown) => format!("{} {}", event.name(), shown.number),
                events::Event::DialogClosed(closed) => {
                    let answer = closed.answer.as_deref().map_or("-".to_string(), |sent| format!("{sent:?}"));
                    format!("{} {} {answer} {}", event.name(), closed.dialog.number, closed.by.name())
                }
                other => other.name().to_string(),
            };
            got.events().iter().map(line).collect()
        }

        /// A menu arrives.
        fn shows(bot: &mut Bot, channel: i32, buttons: &[&str]) {
            hear(bot, SessionEvent::Dialog(menu(channel, buttons)));
        }

        /// Dialog `number` waits, the menu of `Vendor` on -7700: before it
        /// came menus on channel 1, each in place of the one before.
        fn up_to(bot: &mut Bot, number: u64) {
            for _ in 1..number {
                shows(bot, 1, &COLOURS);
            }
            shows(bot, -7700, &COLOURS);
        }

        fn run(bot: &mut Bot, request: DialogRequest, via: Interface) -> Response {
            let (reply, answer) = mpsc::channel();
            assert!(matches!(
                bot.control_as(Request::Dialog(request), reply, false, via, Instant::now()),
                Flow::Continue
            ));
            answer.try_recv().unwrap()
        }

        #[test]
        fn a_menu_and_a_text_box_each_fire_one_event() {
            // Scenarios "Menu" and "Text box" of "Dialog events".
            let (mut bot, got) = recorded_by(full(), &DIALOGS);
            shows(&mut bot, -7700, &COLOURS);
            assert_eq!(told(&got), ["dialog:buttons 1"]);
            hear(&mut bot, SessionEvent::Dialog(text_box(-7701)));
            let events = got.events();
            assert_eq!(events.len(), 1);
            let events::Event::Dialog(shown) = &events[0] else {
                panic!("{events:?}")
            };
            assert_eq!((events[0].name(), shown.number, shown.channel), ("dialog:text", 2, -7701));
            assert_eq!(shown.object.uuid, Some(VENDOR));
            assert!(matches!(&shown.object.owner, Some(events::Owner::Avatar(owner)) if owner.uuid == JANE));
            assert_eq!(shown.object.claimed_owner.as_deref(), Some("Jane Doe"));
            // Nothing was asked of the grid on its account.
            assert_eq!(asked(&mut bot), []);
        }

        #[test]
        fn a_menu_sent_again_fires_again_and_closes_nothing() {
            // Scenario "Menu sent again" of "Dialog events", and "Replaced"
            // of "Dialog closed events".
            let (mut bot, got) = recorded_by(full(), &DIALOGS);
            up_to(&mut bot, 5);
            got.events();
            shows(&mut bot, -7700, &COLOURS);
            assert_eq!(told(&got), ["dialog:buttons 6"]);
            assert!(!bot.commands.dialog_waits(5) && bot.commands.dialog_waits(6));
        }

        #[test]
        fn a_dialog_fires_whatever_rlv_holds() {
            // Scenario "Under restrictions" of "Dialog events".
            let (mut bot, got) = recorded_by(rlv_on(), &DIALOGS);
            says(&mut bot, &collar(), "@recvim=n,recvchat=n");
            shows(&mut bot, -7700, &COLOURS);
            assert_eq!(told(&got), ["dialog:buttons 1"]);
        }

        #[test]
        fn the_operators_answer_and_ignore_fire_a_closed_event() {
            // Scenarios "Answered by the operator" and "Ignored".
            let (mut bot, got) = recorded_by(full(), &DIALOGS);
            up_to(&mut bot, 6);
            got.events();
            assert!(ok(&mut bot, "dialog\tanswer\t6\tGreen").contains("answered dialog 6"));
            assert_eq!(told(&got), ["dialog_closed:answered 6 \"Green\" operator"]);
            assert!(ok(&mut bot, "dialog\tignore\t5").contains("ignored dialog 5"));
            assert_eq!(told(&got), ["dialog_closed:ignored 5 - operator"]);
            // A handler for the family is handed both.
            let (mut bot, got) = recorded_by(full(), &DIALOGS[2..]);
            up_to(&mut bot, 6);
            assert_eq!(told(&got), [] as [String; 0]);
            ok(&mut bot, "dialog\tanswer\t6\tGreen");
            ok(&mut bot, "dialog\tignore\t5");
            assert_eq!(
                told(&got),
                ["dialog_closed:answered 6 \"Green\" operator", "dialog_closed:ignored 5 - operator"]
            );
        }

        #[test]
        fn an_answer_through_xmpp_is_the_operators() {
            // Scenario "Answered through XMPP".
            let (mut bot, got) = recorded_by(full(), &DIALOGS);
            up_to(&mut bot, 6);
            got.events();
            let reply = DialogRequest::Reply {
                which: "6".into(),
                reply: crate::dialogs::Reply::Button(2),
            };
            assert!(matches!(run(&mut bot, reply, Interface::Xmpp), Response::Ok(_)));
            assert_eq!(told(&got), ["dialog_closed:answered 6 \"Green\" operator"]);
        }

        #[test]
        fn an_empty_text_is_an_answer() {
            // Scenario "An empty text".
            let (mut bot, got) = recorded_by(full(), &DIALOGS);
            hear(&mut bot, SessionEvent::Dialog(text_box(-7700)));
            got.events();
            assert!(ok(&mut bot, "dialog\tanswer\t1\t").contains("answered dialog 1"));
            assert_eq!(told(&got), ["dialog_closed:answered 1 \"\" operator"]);
        }

        #[test]
        fn a_handler_asks_whether_the_dialog_of_a_number_waits() {
            // Scenario "A dialog that was answered" of "What a handler can
            // ask the bot".
            let (mut bot, got) = recorded_by(full(), &DIALOGS);
            got.ask_dialogs(&[5, 6, 7]);
            up_to(&mut bot, 6);
            assert_eq!(got.seen().dialogs, [true, true, false]);
            ok(&mut bot, "dialog\tanswer\t6\tGreen");
            assert_eq!(got.seen().dialogs, [true, false, false]);
            shows(&mut bot, -7701, &COLOURS);
            assert_eq!(got.seen().dialogs, [true, false, true]);
            // A dialog that a newer one of its object and channel replaced
            // does not wait.
            shows(&mut bot, 1, &COLOURS);
            assert_eq!(got.seen().dialogs, [false, false, true]);
            // Nor does any after the session was lost.
            hear(&mut bot, SessionEvent::Lost("kicked".to_string()));
            command(&mut bot, "dialog\tlist");
            assert_eq!(got.seen().dialogs, [false, false, false]);
        }

        #[test]
        fn a_lost_session_and_a_refused_answer_close_nothing() {
            // Scenario "Session lost".
            let (mut bot, got) = recorded_by(full(), &DIALOGS);
            shows(&mut bot, -7700, &COLOURS);
            shows(&mut bot, -7701, &COLOURS);
            got.events();
            hear(&mut bot, SessionEvent::Lost("kicked".to_string()));
            bot.pass_changes();
            assert_eq!(told(&got), [] as [String; 0]);
            // Scenario "A refused answer".
            let (mut bot, got) = recorded_by(full(), &DIALOGS);
            up_to(&mut bot, 6);
            got.events();
            assert!(refused(&mut bot, "dialog\tanswer\t6\tgreen").contains("no button \"green\""));
            bot.pass_changes();
            assert_eq!(told(&got), [] as [String; 0]);
            assert!(bot.commands.dialog_waits(6));
        }
    }

    // ----------------------------------------- the avatar's own events

    mod own_events {
        use super::*;
        use events::{Event as Fired, RegionKind, SessionKind, SitChangeKind};
        use russel_protocol::session::Sat;

        /// The full names of the events of `add-session-events`.
        const OWN: [&str; 18] = [
            "session:login",
            "session:lost",
            "region:entered",
            "region:left",
            "teleport:arrived",
            "teleport:failed",
            "sit:seated",
            "sit:stood",
            "sit:failed",
            "attachment:attached",
            "attachment:detached",
            "friend:begun",
            "friend:ended",
            "friend:online",
            "friend:offline",
            "alert",
            "request:friend",
            "moved:sit",
        ];

        /// A bot on a simulator that takes everything, whose recording
        /// handler wants the avatar's own events, a friendship offer and
        /// a sit begun.
        fn watching(config: Config) -> (Bot, Recording) {
            recorded_by(config, &OWN)
        }

        /// What the handler was handed since the last look, each event
        /// written with what it carries.
        fn told(got: &Recording) -> Vec<String> {
            let line = |event: &Fired| {
                let name = event.name();
                match event {
                    Fired::Session(change) => match &change.kind {
                        SessionKind::Login { region } => format!("{name} {region}"),
                        SessionKind::Lost { reason } => format!("{name} {reason}"),
                    },
                    Fired::Region(change) => match &change.kind {
                        RegionKind::Entered { region } => format!("{name} {region}"),
                        RegionKind::Left => name.to_string(),
                    },
                    Fired::Sit(change) => match &change.kind {
                        SitChangeKind::Seated { object, requested } => {
                            let requested = requested.map_or("-".to_string(), |id| id.to_string());
                            format!("{name} {object} {requested}")
                        }
                        SitChangeKind::Stood => name.to_string(),
                        SitChangeKind::Failed { reason } => format!("{name} {reason}"),
                    },
                    Fired::Attachment(change) => format!("{name} {} {}", change.item, change.point),
                    Fired::AttachmentsRestored(restored) => format!("{name} {} {:?}", restored.compared, restored.missing),
                    Fired::Friend(change) => {
                        let names = change.avatar.name.as_deref().unwrap_or("-");
                        format!("{name} {} {names}", change.avatar.uuid)
                    }
                    Fired::Alert(alert) => format!("{name} {}", alert.text),
                    Fired::Teleport(ended) => match &ended.failed {
                        Some(reason) => format!("{name} {reason}"),
                        None => name.to_string(),
                    },
                    other => other.name().to_string(),
                }
            };
            got.events().iter().map(line).collect()
        }

        fn arrives(bot: &mut Bot, region: &str) {
            hear(bot, SessionEvent::RegionEntered(region.to_string()));
        }

        /// The avatar leaves its region for `region`, wearing these prims.
        fn crosses(bot: &mut Bot, region: &str) {
            hear(bot, SessionEvent::RegionLeft { worn: Vec::new() });
            arrives(bot, region);
        }

        fn lost(bot: &mut Bot, reason: &str) {
            hear(bot, SessionEvent::Lost(reason.to_string()));
        }

        fn id(byte: u8) -> Uuid {
            Uuid::from_bytes([byte; 16])
        }

        fn bench() -> Uuid {
            id(0xbe)
        }

        fn collar() -> Uuid {
            id(0xc0)
        }

        fn hud() -> Uuid {
            id(0xd0)
        }

        fn ann() -> Uuid {
            id(0xa1)
        }

        fn seated(bot: &mut Bot, prim: Uuid, requested: Option<Uuid>) {
            hear(bot, SessionEvent::Seated(Sat { prim, requested }));
        }

        fn line(text: &str) -> String {
            text.to_string()
        }

        // ------------------------------------------------ session, region

        #[test]
        fn a_login_fires_the_login_and_then_the_arrival() {
            // Scenarios "Login" of "Session events" and "After a login" of
            // "Region events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            assert_eq!(told(&got), ["session:login Target", "region:entered Target"]);
        }

        #[test]
        fn a_lost_session_fires_lost_and_the_next_login_fires_login() {
            // Scenarios "Kicked" of "Session events" and "Session lost" of
            // "Region events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            lost(&mut bot, "You have been logged off the grid: bye");
            assert_eq!(told(&got), ["session:lost You have been logged off the grid: bye"]);
            arrives(&mut bot, "Target");
            assert_eq!(told(&got), ["session:login Target", "region:entered Target"]);
        }

        #[test]
        fn a_logout_fires_nothing() {
            // Scenario "Stopped" of "Session events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            bot.stopping = true;
            assert!(matches!(bot.apply(SessionEvent::LoggedOut, Instant::now()), Flow::Exit(EXIT_OK)));
            assert_eq!(told(&got), [] as [String; 0]);
            // Nor a session lost while the bot logs out.
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            bot.stopping = true;
            let lost = SessionEvent::Lost("the simulator closed the connection".to_string());
            assert!(matches!(bot.apply(lost, Instant::now()), Flow::Exit(EXIT_OK)));
            assert_eq!(told(&got), [] as [String; 0]);
        }

        #[test]
        fn another_region_fires_left_and_entered_and_no_login() {
            // Scenarios "A teleport is no login" of "Session events" and
            // "Another region" of "Region events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            crosses(&mut bot, "Home");
            assert_eq!(told(&got), ["region:left", "region:entered Home"]);
        }

        #[test]
        fn a_teleport_inside_the_region_fires_no_region_event() {
            // Scenario "Inside the region" of "Region events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            let _answer = send(&mut bot, "tp\t10\t10\t25");
            hear(&mut bot, SessionEvent::TeleportArrived);
            assert_eq!(told(&got), ["teleport:arrived"]);
        }

        // ------------------------------------------------------------ sit

        #[test]
        fn a_sit_on_command_fires_seated_with_what_was_asked_for() {
            // Scenarios "A sit on command" and "Another prim of the
            // linkset" of "Sit events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            let _answer = send(&mut bot, &format!("sit\t{}", bench()));
            seated(&mut bot, bench(), Some(bench()));
            assert_eq!(told(&got), ["moved:sit".to_string(), format!("sit:seated {} {}", bench(), bench())]);
            let (root, cushion) = (id(0x50), id(0x51));
            seated(&mut bot, cushion, Some(root));
            assert_eq!(told(&got), [format!("sit:seated {cushion} {root}")]);
        }

        #[test]
        fn a_sit_of_a_script_has_no_request() {
            // Scenario "Seated by a script" of "Sit events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            seated(&mut bot, bench(), None);
            assert_eq!(told(&got), [format!("sit:seated {} -", bench())]);
        }

        #[test]
        fn standing_up_fires_stood_once_and_only_after_a_sit() {
            // Scenarios "Stood up" and "Never seated" of "Sit events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            // The session says the avatar stands once it is described.
            hear(&mut bot, SessionEvent::Standing);
            crosses(&mut bot, "Home");
            hear(&mut bot, SessionEvent::Standing);
            assert_eq!(
                told(&got),
                [
                    "session:login Target",
                    "region:entered Target",
                    "region:left",
                    "region:entered Home"
                ]
            );
            seated(&mut bot, bench(), Some(bench()));
            got.events();
            let _answer = send(&mut bot, "stand");
            hear(&mut bot, SessionEvent::Standing);
            assert_eq!(told(&got), ["sit:stood"]);
            hear(&mut bot, SessionEvent::Standing);
            assert_eq!(told(&got), [] as [String; 0]);
        }

        #[test]
        fn a_sit_on_the_ground_fires_no_sit_event() {
            // Scenario "On the ground" of "Sit events": the session raises
            // nothing for it.
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            command(&mut bot, "sit\tground");
            assert_eq!(told(&got), ["moved:sit"]);
        }

        #[test]
        fn a_sit_that_fails_fires_failed() {
            // Scenario "A sit that fails" of "Sit events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            let _answer = send(&mut bot, &format!("sit\t{}", bench()));
            hear(
                &mut bot,
                SessionEvent::SitFailed("There is no suitable surface to sit on".to_string()),
            );
            assert_eq!(told(&got), ["moved:sit", "sit:failed There is no suitable surface to sit on"]);
        }

        #[test]
        fn a_session_lost_while_seated_fires_no_stood() {
            // Scenario "Session lost while seated" of "Sit events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            seated(&mut bot, bench(), None);
            got.events();
            lost(&mut bot, "kicked");
            arrives(&mut bot, "Target");
            hear(&mut bot, SessionEvent::Standing);
            assert_eq!(told(&got), ["session:lost kicked", "session:login Target", "region:entered Target"]);
        }

        #[test]
        fn a_sit_of_the_bots_own_and_a_forced_one_fire_seated() {
            // Scenarios "A step of the bot's" and "A forced command" of
            // "The avatar's own events fire whatever caused them".
            let (mut bot, got) = watching(rlv_on());
            arrives(&mut bot, "Target");
            got.events();
            // The sit the bot asks for by itself, holding a seat.
            seated(&mut bot, bench(), Some(bench()));
            assert_eq!(told(&got), [format!("sit:seated {} {}", bench(), bench())]);
            // A collar's forced sit, which the bot carries out.
            says(&mut bot, &super::collar(), &format!("@sit:{}=force", id(0x5e)));
            seated(&mut bot, id(0x5e), Some(id(0x5e)));
            assert_eq!(
                told(&got),
                ["moved:sit".to_string(), format!("sit:seated {} {}", id(0x5e), id(0x5e))]
            );
        }

        // ---------------------------------------------------- attachments

        fn attached(bot: &mut Bot, item: Uuid, point: u8) {
            hear(bot, SessionEvent::Attached { item, point });
        }

        fn detached(bot: &mut Bot, item: Uuid, point: u8) {
            hear(bot, SessionEvent::Detached { item, point });
        }

        fn radio() -> inventory::Item {
            inventory::Item {
                id: id(0x7a),
                parent: id(0x01),
                name: "Radio".to_string(),
                description: String::new(),
                asset_type: inventory::ASSET_OBJECT,
                inv_type: inventory::ASSET_OBJECT,
                flags: 5,
                asset_id: id(0x7b),
                owner: id(0xa1),
                owner_mask: Some(0x7FFF_FFFF),
                group_mask: 0,
                everyone_mask: 0x8000,
                next_owner_mask: 0x0008_2000,
            }
        }

        #[test]
        fn what_is_worn_at_login_fires_attached_once_for_each() {
            // Scenarios "Worn at login" and "Another region" of
            // "Attachment events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            attached(&mut bot, collar(), 39);
            attached(&mut bot, hud(), 35);
            assert_eq!(
                told(&got),
                [
                    format!("attachment:attached {} 39", collar()),
                    format!("attachment:attached {} 35", hud())
                ]
            );
            // The other region shows both again, and nothing went.
            hear(&mut bot, SessionEvent::RegionLeft { worn: vec![id(0x11)] });
            arrives(&mut bot, "Home");
            attached(&mut bot, collar(), 39);
            attached(&mut bot, hud(), 35);
            assert_eq!(told(&got), ["region:left", "region:entered Home"]);
        }

        #[test]
        fn what_goes_fires_detached_once() {
            // Scenario "Detached" of "Attachment events", by its own
            // script.
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            attached(&mut bot, collar(), 39);
            got.events();
            detached(&mut bot, collar(), 39);
            assert_eq!(told(&got), [format!("attachment:detached {} 39", collar())]);
            // What the bot did not know to be worn.
            detached(&mut bot, collar(), 39);
            detached(&mut bot, hud(), 35);
            assert_eq!(told(&got), [] as [String; 0]);
        }

        #[test]
        fn a_new_login_forgets_what_was_worn_without_an_event() {
            // Scenario "After a new login" of "Attachment events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            attached(&mut bot, collar(), 39);
            got.events();
            lost(&mut bot, "kicked");
            arrives(&mut bot, "Target");
            attached(&mut bot, collar(), 39);
            assert_eq!(
                told(&got),
                [
                    "session:lost kicked".to_string(),
                    "session:login Target".to_string(),
                    "region:entered Target".to_string(),
                    format!("attachment:attached {} 39", collar()),
                ]
            );
        }

        #[test]
        fn the_attach_and_detach_commands_are_answered_as_before_and_fire() {
            // Scenarios "Attached on command" and "Detached", by
            // `detach`, of "Attachment events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            let answer = send(&mut bot, "attach\tObjects/Radio\tleft hand");
            let (job, _, _) = bot.grid_mut().jobs.remove(0);
            testing::inventory_answered(&mut bot, job, Ok(inventory::Outcome::Found(radio())));
            assert_eq!(asked(&mut bot), [commands::testing::Call::Attach(radio(), 5)]);
            attached(&mut bot, radio().id, 5);
            let Ok(Response::Ok(Some(text))) = answer.try_recv() else {
                panic!("the attach is answered")
            };
            assert!(text.contains("\"Radio\"") && text.ends_with("is attached to Left Hand"), "{text}");
            assert_eq!(told(&got), [format!("attachment:attached {} 5", radio().id)]);
            bot.grid_mut().attached = vec![(radio().id, 5)];
            let answer = send(&mut bot, "detach\tObjects/Radio");
            let (job, _, _) = bot.grid_mut().jobs.remove(0);
            testing::inventory_answered(&mut bot, job, Ok(inventory::Outcome::Found(radio())));
            assert_eq!(asked(&mut bot), [commands::testing::Call::Detach(radio().id)]);
            detached(&mut bot, radio().id, 5);
            let Ok(Response::Ok(Some(text))) = answer.try_recv() else {
                panic!("the detach is answered")
            };
            assert!(text.starts_with("detached \"Radio\""), "{text}");
            assert_eq!(told(&got), [format!("attachment:detached {} 5", radio().id)]);
        }

        fn worn_object(item: Uuid, name: &str) -> inventory::Item {
            inventory::Item {
                id: item,
                name: name.to_string(),
                asset_type: inventory::ASSET_OBJECT,
                inv_type: inventory::ASSET_OBJECT,
                ..inventory::Item::default()
            }
        }

        #[test]
        fn the_outfit_is_restored_once_the_last_object_of_the_folder_shows() {
            // Scenario "The simulator brings everything" of "When the
            // outfit is complete".
            let (mut bot, got) = recorded_by(full(), &["attachment:attached", "attachments_restored"]);
            bot.grid_mut().outfit = true;
            let entered = Instant::now();
            hear_at(&mut bot, SessionEvent::RegionEntered("Target".to_string()), entered);
            // The folder is read at once.
            testing::attachments_due(&mut bot, entered);
            let jobs = std::mem::take(&mut bot.grid_mut().jobs);
            let [(job, _, inventory::What::OutfitObjects)] = &jobs[..] else {
                panic!("expected the Current Outfit folder asked for, got {jobs:?}")
            };
            let listed = vec![worn_object(collar(), "Collar"), worn_object(hud(), "HUD")];
            testing::inventory_answered(&mut bot, *job, Ok(inventory::Outcome::Items(listed)));
            assert_eq!(told(&got), [] as [String; 0]);
            assert_eq!(handler::View::attachments_restored(&bot), None);
            for (item, point, after) in [(collar(), 39, 2), (hud(), 35, 4)] {
                bot.grid_mut().attached.push((item, point));
                hear_at(
                    &mut bot,
                    SessionEvent::Attached { item, point },
                    entered + Duration::from_secs(after),
                );
            }
            assert_eq!(
                told(&got),
                [
                    format!("attachment:attached {} 39", collar()),
                    format!("attachment:attached {} 35", hud()),
                    "attachments_restored true []".to_string(),
                ]
            );
            let kept = handler::View::attachments_restored(&bot).expect("kept for the handlers");
            assert!(kept.compared && kept.missing.is_empty());
            // Not again at the comparison, which asks for nothing.
            testing::attachments_due(&mut bot, entered + commands::RESTORE_DELAY);
            assert_eq!(told(&got), [] as [String; 0]);
            assert_eq!(asked(&mut bot), []);
            // Forgotten with the session.
            lost(&mut bot, "kicked");
            assert_eq!(handler::View::attachments_restored(&bot), None);
        }

        // -------------------------------------------------------- friends

        /// A bot whose friends are Jane and John, who show when they are
        /// online, and Hugo, who does not.
        fn befriended() -> (Bot, Recording) {
            let (mut bot, got) = watching(full());
            bot.grid_mut().friends = friends::Friends::new(&[(jane_id(), friends::SEE_ONLINE), (john(), friends::SEE_ONLINE), (hugo(), 0)]);
            arrives(&mut bot, "Target");
            got.events();
            (bot, got)
        }

        fn john() -> Uuid {
            id(0x2b)
        }

        fn hugo() -> Uuid {
            id(0x3c)
        }

        /// The simulator's notice that these came online.
        fn online(bot: &mut Bot, ids: &[Uuid]) {
            for event in bot.grid_mut().notice_online(ids) {
                hear(bot, event);
            }
        }

        fn offline(bot: &mut Bot, ids: &[Uuid]) {
            for event in bot.grid_mut().notice_offline(ids) {
                hear(bot, event);
            }
        }

        #[test]
        fn friendships_that_begin_or_end_fire_and_are_logged_as_before() {
            // Scenarios "An offer of the avatar's is accepted" and "Ended by
            // the friend" of "Friendship events".
            let (mut bot, got) = befriended();
            commands::take_log();
            hear(&mut bot, SessionEvent::FriendshipBegun(ann()));
            hear(&mut bot, SessionEvent::FriendshipEnded(jane_id()));
            assert_eq!(
                told(&got),
                [format!("friend:begun {} -", ann()), format!("friend:ended {} -", jane_id())]
            );
            assert_eq!(
                commands::take_log(),
                [
                    format!("{} accepted the avatar's offer of friendship", ann()),
                    format!("{} ended the friendship with the avatar", jane_id()),
                ]
            );
        }

        #[test]
        fn a_friend_carries_the_names_the_bot_knows() {
            let (mut bot, got) = befriended();
            let names = names::Names {
                legacy: "Jane Doe".to_string(),
                display: "JD".to_string(),
            };
            bot.names_resolved(vec![(jane_id(), names)], Vec::new(), Instant::now());
            online(&mut bot, &[jane_id()]);
            assert_eq!(told(&got), [format!("friend:online {} Jane Doe", jane_id())]);
        }

        #[test]
        fn an_offer_the_bot_accepts_fires_no_begun() {
            // Scenario "An offer the bot accepts" of "Friendship events".
            let (mut bot, got) = befriended();
            let offer = SessionEvent::FriendshipOffered {
                from: ann(),
                name: "Ann Poe".to_string(),
                transaction: id(0x08),
                text: "Will you be my friend?".to_string(),
            };
            hear(&mut bot, offer);
            let _answer = send(&mut bot, "accept\tfriend");
            // The calling cards folder is found, and the offer accepted.
            let (job, _, _) = bot.grid_mut().jobs.remove(0);
            testing::inventory_answered(&mut bot, job, Ok(inventory::Outcome::Folder(id(0xcc))));
            let accepted = commands::testing::Call::AnswerFriendship(ann(), id(0x08), id(0xcc), true);
            assert!(asked(&mut bot).contains(&accepted), "the offer is accepted");
            assert_eq!(told(&got), ["request:friend"]);
        }

        #[test]
        fn notices_fire_online_and_offline_for_a_change_only() {
            // Scenarios "A friend comes online", "A friend goes offline",
            // "A notice that changes nothing", "A stranger" and "A friend
            // that hides its status" of "Friend status events".
            let (mut bot, got) = befriended();
            online(&mut bot, &[jane_id()]);
            assert_eq!(told(&got), [format!("friend:online {} -", jane_id())]);
            online(&mut bot, &[jane_id()]);
            online(&mut bot, &[ann(), hugo()]);
            assert_eq!(told(&got), [] as [String; 0]);
            offline(&mut bot, &[jane_id(), hugo(), ann()]);
            assert_eq!(told(&got), [format!("friend:offline {} -", jane_id())]);
        }

        #[test]
        fn the_notice_after_a_login_fires_for_each_friend_online() {
            // Scenarios "Online at login" and "Session lost" of "Friend
            // status events".
            let (mut bot, got) = befriended();
            online(&mut bot, &[jane_id(), john()]);
            assert_eq!(
                told(&got),
                [format!("friend:online {} -", jane_id()), format!("friend:online {} -", john())]
            );
            lost(&mut bot, "kicked");
            assert_eq!(told(&got), ["session:lost kicked"]);
            // A new login has its own list, in which nobody is online yet.
            bot.grid_mut().friends = friends::Friends::new(&[(jane_id(), friends::SEE_ONLINE)]);
            arrives(&mut bot, "Target");
            online(&mut bot, &[jane_id()]);
            assert_eq!(
                told(&got),
                [
                    "session:login Target".to_string(),
                    "region:entered Target".to_string(),
                    format!("friend:online {} -", jane_id()),
                ]
            );
            // A friendship that ends fires no `friend:offline`.
            hear(&mut bot, SessionEvent::FriendshipEnded(jane_id()));
            assert_eq!(told(&got), [format!("friend:ended {} -", jane_id())]);
        }

        // ---------------------------------------------------------- alert

        #[test]
        fn every_alert_fires_and_is_logged_as_before() {
            // Scenario "Any alert" of "Alert events".
            let (mut bot, got) = watching(full());
            arrives(&mut bot, "Target");
            got.events();
            commands::take_log();
            hear(&mut bot, SessionEvent::Alert("There is no suitable surface to sit on".to_string()));
            assert_eq!(told(&got), ["alert There is no suitable surface to sit on"]);
            assert_eq!(
                commands::take_log(),
                [line("simulator alert: There is no suitable surface to sit on")]
            );
        }
    }

    // ------------------------------------------- lookups for the handlers

    use events::{Found, Lookup};

    fn janes_names() -> names::Names {
        names::Names {
            legacy: "Jane Doe".to_string(),
            display: "JD".to_string(),
        }
    }

    /// A bot on a stand-in simulator with a recording handler that has
    /// the bot look `lookup` up, and asks what came of it whenever the
    /// bot calls it.
    fn looking_up(lookup: Lookup, now: Instant) -> (Bot, Recording) {
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        got.look_up(lookup);
        got.ask_lookups(&[lookup]);
        pass(&mut bot, now);
        (bot, got)
    }

    #[test]
    fn a_name_looked_up_for_a_handler_is_told_once_the_grid_answers() {
        // Scenarios "A name looked up for a handler" and "Still asking"
        // of "Looking a value up".
        let now = Instant::now();
        let (mut bot, got) = looking_up(Lookup::Names(jane_id()), now);
        assert_eq!(bot.recorder.take_lookups(), [jane_id()]);
        assert_eq!(got.seen().looked_up, [None]);
        assert_eq!(bot.next_deadline(), Some(now + msglog::NAME_WAIT));
        got.nexts();
        bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now + Duration::from_secs(1));
        assert!(got.nexts() > 0, "the handler is asked for its next step");
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Names(janes_names())))]);
        assert_eq!(bot.next_deadline(), None);
    }

    #[test]
    fn a_lookup_not_answered_in_time_has_failed() {
        // Scenario "Failed" of "Looking a value up".
        let now = Instant::now();
        let (mut bot, got) = looking_up(Lookup::Names(jane_id()), now);
        got.nexts();
        pass(&mut bot, now + msglog::NAME_WAIT - Duration::from_millis(1));
        assert_eq!(got.seen().looked_up, [None]);
        pass(&mut bot, now + msglog::NAME_WAIT);
        assert!(got.nexts() > 0);
        assert_eq!(got.seen().looked_up, [Some(Err(lookups::too_late(msglog::NAME_WAIT)))]);
        // An answer after that is the message log's alone.
        bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now + msglog::NAME_WAIT);
        assert_eq!(got.seen().looked_up, [Some(Err(lookups::too_late(msglog::NAME_WAIT)))]);
    }

    #[test]
    fn names_the_bot_knows_are_told_without_the_grid() {
        // Scenario "Known already" of "Looking a value up".
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        bot.recorder.want(jane_id(), now);
        bot.recorder.take_lookups();
        bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now);
        got.look_up(Lookup::Names(jane_id()));
        got.ask_lookups(&[Lookup::Names(jane_id())]);
        pass(&mut bot, now);
        assert_eq!(bot.recorder.take_lookups(), Vec::<Uuid>::new());
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Names(janes_names())))]);
    }

    #[test]
    fn a_second_handler_joins_the_lookup_under_way() {
        // The grid is asked once for a value two handlers wait for.
        let now = Instant::now();
        let (first, first_got) = recording("first", &["im:avatar"]);
        let (second, second_got) = recording("second", &["im:avatar"]);
        let mut bot = bot_with(full(), vec![first, second]);
        bot.grid = Some(commands::testing::FakeGrid::default());
        for got in [&first_got, &second_got] {
            got.look_up(Lookup::Names(jane_id()));
            got.ask_lookups(&[Lookup::Names(jane_id())]);
        }
        pass(&mut bot, now);
        assert_eq!(bot.recorder.take_lookups(), [jane_id()]);
        bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now);
        for got in [&first_got, &second_got] {
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Names(janes_names())))]);
        }
    }

    #[test]
    fn an_avatar_the_grid_does_not_know_has_no_names() {
        let now = Instant::now();
        let (mut bot, got) = looking_up(Lookup::Names(jane_id()), now);
        bot.names_resolved(vec![], vec![jane_id()], now);
        assert!(matches!(&got.seen().looked_up[..], [Some(Err(_))]));
        let (mut bot, got) = looking_up(Lookup::Names(jane_id()), now);
        bot.names_failed(&[jane_id()], now);
        assert_eq!(got.seen().looked_up, [Some(Err("the name lookup failed".to_string()))]);
    }

    #[test]
    fn a_lookup_without_a_session_fails_at_once() {
        // Scenario "No session" of "Lookups behind a lazy value".
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        bot.grid_mut().offline = true;
        got.look_up(Lookup::Names(jane_id()));
        got.ask_lookups(&[Lookup::Names(jane_id())]);
        pass(&mut bot, now);
        assert_eq!(got.seen().looked_up, [Some(Err("there is no session".to_string()))]);
        assert_eq!(bot.recorder.take_lookups(), Vec::<Uuid>::new());
    }

    #[test]
    fn a_group_none_of_the_avatars_is_named_by_its_profile() {
        // Scenario "A group that is none of the avatar's".
        use crate::groups::testing::profile;
        use commands::testing::Call;
        let now = Instant::now();
        let club = Uuid::from_bytes([0xC1; 16]);
        let (mut bot, got) = looking_up(Lookup::Group(club), now);
        assert_eq!(asked(&mut bot), [Call::GroupProfile(club)]);
        assert_eq!(got.seen().looked_up, [None]);
        hear_at(&mut bot, SessionEvent::GroupProfile(profile(club, "Club", 0, false)), now);
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Name("Club".to_string())))]);
    }

    #[test]
    fn one_of_the_avatars_groups_is_named_at_once() {
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        let builders = in_builders(&mut bot);
        asked(&mut bot);
        got.look_up(Lookup::Group(builders));
        got.ask_lookups(&[Lookup::Group(builders)]);
        pass(&mut bot, now);
        assert_eq!(asked(&mut bot), []);
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Name("Builders".to_string())))]);
    }

    #[test]
    fn an_experience_is_named_by_the_service_that_names_experiences() {
        use commands::testing::Call;
        let now = Instant::now();
        let realms = Uuid::from_bytes([0xE1; 16]);
        let (mut bot, got) = looking_up(Lookup::Experience(realms), now);
        assert_eq!(asked(&mut bot), [Call::Experience(realms)]);
        experience_named(&mut bot, realms, Some("Realms"));
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Name("Realms".to_string())))]);
        // One the service cannot name has failed.
        let other = Uuid::from_bytes([0xE2; 16]);
        got.look_up(Lookup::Experience(other));
        got.ask_lookups(&[Lookup::Experience(other)]);
        pass(&mut bot, now);
        experience_named(&mut bot, other, None);
        assert!(matches!(&got.seen().looked_up[..], [Some(Err(_))]));
    }

    #[test]
    fn an_owner_is_asked_of_the_simulator_and_kept_for_later_events() {
        // Scenario "A person that is looked up" as the bot answers it, and
        // what it keeps for the next message of the object.
        use commands::testing::Call;
        let now = Instant::now();
        let ball = Uuid::from_bytes([0xBA; 16]);
        let (mut bot, got) = looking_up(Lookup::Owner(ball), now);
        got.want(&["im:object"]);
        assert_eq!(asked(&mut bot), [Call::OwnerOf(ball)]);
        let owner = SessionEvent::ObjectOwner {
            object: ball,
            owner: jane_id(),
            group: Uuid::nil(),
            name: Some("Ball".to_string()),
        };
        hear_at(&mut bot, owner, now);
        let Some(Some(Ok(Found::Owner(events::Owner::Avatar(avatar))))) = got.seen().looked_up.first().cloned() else {
            panic!("{:?}", got.seen().looked_up)
        };
        assert_eq!(avatar.uuid, jane_id());
        // The next message of the ball is ready with its owner.
        let source = session::Source::Object {
            id: Some(ball),
            name: "Ball".to_string(),
            owner: Uuid::nil(),
            group_owned: false,
        };
        let message = session::Message {
            kind: "object".to_string(),
            source,
            sent_at: None,
            text: "hello".to_string(),
        };
        hear_at(&mut bot, SessionEvent::InstantMessage(message), now);
        let events = got.events();
        let Some(events::Event::Im(im)) = events.last() else {
            panic!("{events:?}")
        };
        let events::Sender::Object(object) = &im.sender else {
            panic!("{:?}", im.sender)
        };
        assert!(matches!(&object.owner, Some(events::Owner::Avatar(owner)) if owner.uuid == jane_id()));
        // A group that owns an object is a group.
        let crate_ = Uuid::from_bytes([0xCA; 16]);
        got.look_up(Lookup::Owner(crate_));
        got.ask_lookups(&[Lookup::Owner(crate_)]);
        pass(&mut bot, now);
        let builders = crate::groups::testing::builders();
        let owner = SessionEvent::ObjectOwner {
            object: crate_,
            owner: builders,
            group: builders,
            name: None,
        };
        hear_at(&mut bot, owner, now);
        assert!(matches!(
            got.seen().looked_up.first(),
            Some(Some(Ok(Found::Owner(events::Owner::Group(group))))) if group.uuid == builders
        ));
    }

    #[test]
    fn a_display_name_looked_up_once_is_ready_the_next_time() {
        // Scenario "Ready the next time" of "A value is looked up once for
        // an event".
        let now = Instant::now();
        let (mut bot, got) = looking_up(Lookup::Names(jane_id()), now);
        bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now);
        got.events();
        hear_at(&mut bot, im_from(jane_id(), "Jane Doe", "again"), now + Duration::from_secs(60));
        let events = got.events();
        let Some(events::Event::Im(im)) = events.last() else {
            panic!("{events:?}")
        };
        let events::Sender::Avatar(avatar) = &im.sender else {
            panic!("{:?}", im.sender)
        };
        assert_eq!(avatar.display_name.as_deref(), Some("JD"));
    }

    #[test]
    fn the_groups_looked_up_for_a_handler_are_told_when_the_grid_lists_them() {
        // Scenario "The groups looked up for a handler" of "Looking a
        // value up", and "Nothing asked" of "The lookup behind a list the
        // bot keeps".
        let now = Instant::now();
        let builders = crate::groups::testing::builders();
        let (mut bot, got) = looking_up(Lookup::Groups, now);
        got.ask(&[], &[builders], &[]);
        pass(&mut bot, now);
        assert_eq!(got.seen().looked_up, [None], "still asking");
        assert_eq!(got.seen().members, [None]);
        assert_eq!(asked(&mut bot), [], "nothing is asked of the grid");
        assert_eq!(bot.recorder.take_lookups(), Vec::<Uuid>::new());
        assert_eq!(bot.next_deadline(), Some(now + msglog::NAME_WAIT));
        got.nexts();
        let groups = vec![crate::groups::testing::member(builders, "Builders", 0, true)];
        hear_at(&mut bot, SessionEvent::Groups(groups), now + Duration::from_secs(1));
        assert!(got.nexts() > 0, "the handler is asked for its next step");
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
        assert_eq!(got.seen().members, [Some(true)]);
        assert_eq!(bot.next_deadline(), None);
    }

    #[test]
    fn the_groups_listed_already_are_told_at_once() {
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        in_builders(&mut bot);
        asked(&mut bot);
        got.look_up(Lookup::Groups);
        got.ask_lookups(&[Lookup::Groups]);
        pass(&mut bot, now);
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
        assert_eq!(asked(&mut bot), []);
    }

    #[test]
    fn the_groups_that_do_not_come_have_failed() {
        // Scenario "The list does not come" of "The lookup behind a list
        // the bot keeps".
        let now = Instant::now();
        let (mut bot, got) = looking_up(Lookup::Groups, now);
        got.nexts();
        pass(&mut bot, now + msglog::NAME_WAIT - Duration::from_millis(1));
        assert_eq!(got.seen().looked_up, [None]);
        pass(&mut bot, now + msglog::NAME_WAIT);
        assert!(got.nexts() > 0);
        assert_eq!(got.seen().looked_up, [Some(Err(lookups::too_late(msglog::NAME_WAIT)))]);
        assert_eq!(asked(&mut bot), [], "nothing was asked of the grid");
    }

    #[test]
    fn the_friends_are_told_at_once_in_a_session() {
        let now = Instant::now();
        let (bot, got) = looking_up(Lookup::Friends, now);
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
        assert_eq!(bot.next_deadline(), None);
    }

    #[test]
    fn the_friends_without_a_session_have_no_value_at_once() {
        // Scenario "Friends without a session" of "Looking a value up".
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        bot.grid_mut().offline = true;
        got.look_up(Lookup::Friends);
        got.ask_lookups(&[Lookup::Friends]);
        pass(&mut bot, now);
        assert_eq!(got.seen().looked_up, [Some(Err("there is no session".to_string()))]);
        assert_eq!(bot.next_deadline(), None, "nothing is waited for");
    }

    #[test]
    fn the_groups_of_the_session_before_are_not_told_after_a_login() {
        // The session is lost and the next one begins within
        // `NAME_WAIT`: the stand-in grid stays online for it. The groups
        // found for the session before are no answer for this one.
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        in_builders(&mut bot);
        got.look_up(Lookup::Groups);
        got.ask_lookups(&[Lookup::Groups]);
        pass(&mut bot, now);
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
        bot.drop_session();
        got.look_up(Lookup::Groups);
        pass(&mut bot, now + Duration::from_secs(1));
        assert_eq!(got.seen().looked_up, [None], "the bot is still asking");
        // The list of this session answers it.
        in_builders(&mut bot);
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
    }

    #[test]
    fn a_lookup_of_the_groups_under_way_fails_when_the_session_is_lost() {
        let now = Instant::now();
        let (mut bot, got) = looking_up(Lookup::Groups, now);
        bot.drop_session();
        pass(&mut bot, now);
        assert_eq!(got.seen().looked_up, [Some(Err("the session was lost".to_string()))]);
    }

    #[test]
    fn a_lookup_under_way_fails_when_the_session_is_lost() {
        let now = Instant::now();
        let (mut bot, got) = looking_up(Lookup::Names(jane_id()), now);
        bot.drop_session();
        pass(&mut bot, now);
        assert_eq!(got.seen().looked_up, [Some(Err("the session was lost".to_string()))]);
    }

    // ----------------------------------------------- an avatar by name

    fn by_name(name: &str) -> Lookup {
        Lookup::Avatar(events::AvatarName::of(name))
    }

    fn sam_id() -> Uuid {
        Uuid::from_bytes([0x55; 16])
    }

    /// The searches for avatars the stand-in grid was asked for since the
    /// last look: the query and the text searched for.
    fn searches(bot: &mut Bot) -> Vec<(Uuid, String)> {
        use commands::testing::Call;
        let find = |call: Call| match call {
            Call::Find(query, text) => Some((query, text)),
            _ => None,
        };
        asked(bot).into_iter().filter_map(find).collect()
    }

    /// The one search the stand-in grid was asked for since the last look.
    fn one_search(bot: &mut Bot) -> Uuid {
        let searched = searches(bot);
        let [(query, _)] = searched[..] else {
            panic!("one search: {searched:?}")
        };
        query
    }

    fn found(id: Uuid, name: &str, names: Option<&names::Names>) -> Option<events::Outcome> {
        Some(Ok(Found::Avatar(events::Avatar::new(id, name, names))))
    }

    #[test]
    fn a_name_the_grid_finds() {
        // Scenarios "A name the grid finds" of "The lookup of an avatar"
        // and "An avatar looked up by name for a handler" of "Looking a
        // value up".
        let now = Instant::now();
        let (mut bot, got) = looking_up(by_name("jane doe"), now);
        let searched = searches(&mut bot);
        assert_eq!(searched.len(), 1, "{searched:?}");
        assert_eq!(searched[0].1, "jane doe");
        assert_eq!(got.seen().looked_up, [None], "still asking");
        assert_eq!(bot.next_deadline(), Some(now + msglog::NAME_WAIT));
        got.nexts();
        let doering = Uuid::from_bytes([0x4E; 16]);
        let answer = [(doering, "Jane Doering".to_string()), (jane_id(), "Jane Doe".to_string())];
        bot.avatars_found(searched[0].0, &answer, now + Duration::from_secs(1));
        assert!(got.nexts() > 0, "the handler is asked for its next step");
        assert_eq!(got.seen().looked_up, [found(jane_id(), "Jane Doe", None)]);
        assert_eq!(bot.next_deadline(), None);
        // A command for the name asks nothing now.
        assert_eq!(
            ok(&mut bot, "spawn\tim\tjane.doe\tagain"),
            format!("sent to Jane Doe <{}>", jane_id())
        );
        assert_eq!(searches(&mut bot), []);
    }

    #[test]
    fn a_name_resolved_for_a_command_is_found_at_once() {
        // Scenario "A name resolved for a command".
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        let answer = send(&mut bot, "im\tJane Doe\thello");
        let query = one_search(&mut bot);
        bot.avatars_found(query, &[(jane_id(), "Jane Doe".to_string())], now);
        assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
        asked(&mut bot);
        got.ask_avatars(&["jane doe", "sam poe"], &[]);
        got.look_up(by_name("JANE DOE"));
        got.ask_lookups(&[by_name("jane doe")]);
        pass(&mut bot, now);
        assert_eq!(got.seen().looked_up, [found(jane_id(), "Jane Doe", None)]);
        assert_eq!(asked(&mut bot), [], "the grid is asked nothing");
        // The view has her too, and nobody it has not heard of.
        assert_eq!(got.seen().named, [Some(events::Avatar::new(jane_id(), "Jane Doe", None)), None]);
    }

    #[test]
    fn a_name_the_bot_has_seen_is_found_at_once_with_its_display_name() {
        // Scenario "A name the bot has seen".
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now);
        got.ask_avatars(&["jane doe"], &[jane_id(), sam_id()]);
        got.look_up(by_name("Jane.Doe"));
        got.ask_lookups(&[by_name("jane doe")]);
        pass(&mut bot, now);
        let jane = events::Avatar::new(jane_id(), "", Some(&janes_names()));
        assert_eq!(jane.display_name.as_deref(), Some("JD"));
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Avatar(jane.clone())))]);
        assert_eq!(asked(&mut bot), [], "the grid is asked nothing");
        // Scenario "A UUID the bot has the names of": the view has her by
        // name and by UUID, with both names, and nobody else.
        assert_eq!(got.seen().named, [Some(jane.clone())]);
        assert_eq!(got.seen().avatars_of, [Some(jane), None]);
    }

    #[test]
    fn one_word_is_the_name_with_the_last_name_resident() {
        // Scenario "One word".
        let now = Instant::now();
        let (mut bot, got) = looking_up(by_name("sitbot"), now);
        let searched = searches(&mut bot);
        assert_eq!(searched.len(), 1, "{searched:?}");
        // The search is for the first name, as a command's is.
        assert_eq!(searched[0].1, "sitbot");
        let sitbot = Uuid::from_bytes([0x5B; 16]);
        bot.avatars_found(searched[0].0, &[(sitbot, "SitBot Resident".to_string())], now);
        assert_eq!(got.seen().looked_up, [found(sitbot, "SitBot Resident", None)]);
        assert_eq!(by_name("sitbot"), by_name("SitBot Resident"));
    }

    #[test]
    fn a_uuid_is_looked_up_by_the_names_of_the_avatar() {
        // Scenarios "A UUID the bot has the names of" and "A UUID the bot
        // asks for": by UUID the lookup is that of the avatar's names.
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now);
        got.look_up(Lookup::Names(jane_id()));
        got.look_up(Lookup::Names(sam_id()));
        got.ask_lookups(&[Lookup::Names(jane_id()), Lookup::Names(sam_id())]);
        got.ask_avatars(&[], &[sam_id()]);
        pass(&mut bot, now);
        assert_eq!(bot.recorder.take_lookups(), [sam_id()], "Sam's names are asked for");
        assert_eq!(got.seen().looked_up, [Some(Ok(Found::Names(janes_names()))), None]);
        assert_eq!(got.seen().avatars_of, [None]);
        let sams = names::Names {
            legacy: "Sam Poe".to_string(),
            display: "Sammy".to_string(),
        };
        bot.names_resolved(vec![(sam_id(), sams.clone())], vec![], now + Duration::from_secs(1));
        assert_eq!(got.seen().looked_up[1], Some(Ok(Found::Names(sams.clone()))));
        assert_eq!(got.seen().avatars_of, [Some(events::Avatar::new(sam_id(), "", Some(&sams)))]);
    }

    #[test]
    fn one_search_serves_a_command_and_a_lookup() {
        // Scenario "One search for two": the command first.
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        let answer = send(&mut bot, "im\tSam Poe\thello");
        let query = one_search(&mut bot);
        got.look_up(by_name("sam poe"));
        got.ask_lookups(&[by_name("sam poe")]);
        pass(&mut bot, now);
        assert_eq!(searches(&mut bot), [], "the grid is asked once");
        assert_eq!(got.seen().looked_up, [None]);
        bot.avatars_found(query, &[(sam_id(), "Sam Poe".to_string())], now);
        assert_eq!(got.seen().looked_up, [found(sam_id(), "Sam Poe", None)]);
        assert_eq!(answer.try_recv(), Ok(Response::Ok(Some(format!("sent to Sam Poe <{}>", sam_id())))));
        // The lookup first, and a command for the name joins its search.
        let (mut bot, got) = looking_up(by_name("Sam Poe"), now);
        let query = one_search(&mut bot);
        let answer = send(&mut bot, "im\tsam.poe\thello");
        assert_eq!(searches(&mut bot), [], "the grid is asked once");
        bot.avatars_found(query, &[(sam_id(), "Sam Poe".to_string())], now);
        assert_eq!(got.seen().looked_up, [found(sam_id(), "Sam Poe", None)]);
        assert_eq!(answer.try_recv(), Ok(Response::Ok(Some(format!("sent to Sam Poe <{}>", sam_id())))));
    }

    #[test]
    fn nobody_of_that_name() {
        // Scenarios "Nobody of that name" of "An avatar lookup that fails"
        // and of "Looking a value up".
        let now = Instant::now();
        let (mut bot, got) = looking_up(by_name("jane do"), now);
        let query = one_search(&mut bot);
        got.nexts();
        let doering = Uuid::from_bytes([0x4E; 16]);
        let answer = [(jane_id(), "Jane Doe".to_string()), (doering, "Jane Doering".to_string())];
        bot.avatars_found(query, &answer, now);
        assert!(got.nexts() > 0, "the handler is asked for its next step");
        let [Some(Err(reason))] = &got.seen().looked_up[..] else {
            panic!("failed: {:?}", got.seen().looked_up)
        };
        assert!(reason.contains("nobody named `jane do`"), "{reason}");
    }

    #[test]
    fn a_uuid_that_is_no_avatars_has_failed() {
        // Scenario "A UUID that is no avatar's".
        let now = Instant::now();
        let group = Uuid::from_bytes([0x6B; 16]);
        let (mut bot, got) = looking_up(Lookup::Names(group), now);
        assert_eq!(bot.recorder.take_lookups(), [group]);
        bot.names_resolved(vec![], vec![group], now);
        assert!(matches!(&got.seen().looked_up[..], [Some(Err(_))]), "{:?}", got.seen().looked_up);
    }

    #[test]
    fn a_search_not_answered_in_time_has_failed() {
        // Scenario "No answer".
        let now = Instant::now();
        let (mut bot, got) = looking_up(by_name("sam poe"), now);
        let query = one_search(&mut bot);
        pass(&mut bot, now + msglog::NAME_WAIT - Duration::from_millis(1));
        assert_eq!(got.seen().looked_up, [None]);
        pass(&mut bot, now + msglog::NAME_WAIT);
        assert_eq!(got.seen().looked_up, [Some(Err(lookups::too_late(msglog::NAME_WAIT)))]);
        // An answer after that changes nothing for it.
        bot.avatars_found(query, &[(sam_id(), "Sam Poe".to_string())], now + msglog::NAME_WAIT);
        assert_eq!(got.seen().looked_up, [Some(Err(lookups::too_late(msglog::NAME_WAIT)))]);
    }

    #[test]
    fn a_search_that_fails_fails_the_lookup() {
        let now = Instant::now();
        let (mut bot, got) = looking_up(by_name("sam poe"), now);
        let query = one_search(&mut bot);
        let failed = NetEvent::AvatarSearchFailed {
            query,
            reason: "HTTP 500".to_string(),
        };
        assert!(matches!(bot.handle(Event::Net(failed)), Flow::Continue));
        assert_eq!(got.seen().looked_up, [Some(Err("HTTP 500".to_string()))]);
    }

    #[test]
    fn a_name_without_a_session_fails_at_once() {
        // Scenario "No session".
        let now = Instant::now();
        let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
        bot.grid_mut().offline = true;
        got.look_up(by_name("sam poe"));
        got.ask_lookups(&[by_name("sam poe")]);
        pass(&mut bot, now);
        assert_eq!(got.seen().looked_up, [Some(Err("there is no session".to_string()))]);
        assert_eq!(bot.next_deadline(), None, "nothing is waited for");
    }

    #[test]
    fn a_text_that_is_no_name_fails_at_once() {
        // Scenario "A text that is no name".
        let now = Instant::now();
        let (mut bot, got) = looking_up(by_name("three words here"), now);
        assert_eq!(by_name("three words here"), Lookup::Avatar(events::AvatarName::NONE));
        assert_eq!(asked(&mut bot), [], "the grid is asked nothing");
        let [Some(Err(reason))] = &got.seen().looked_up[..] else {
            panic!("failed: {:?}", got.seen().looked_up)
        };
        assert!(reason.contains("no avatar's name"), "{reason}");
        assert_eq!(bot.next_deadline(), None);
    }

    #[test]
    fn a_name_nobody_has_is_asked_for_again_for_a_later_event() {
        // Scenario "Asked again for a later event".
        let now = Instant::now();
        let (mut bot, got) = looking_up(by_name("nobody here"), now);
        let query = one_search(&mut bot);
        bot.avatars_found(query, &[], now);
        assert!(matches!(&got.seen().looked_up[..], [Some(Err(_))]));
        let later = now + Duration::from_secs(60);
        got.look_up(by_name("nobody here"));
        pass(&mut bot, later);
        assert_eq!(searches(&mut bot).len(), 1, "the grid's search is asked again");
    }

    // ------------------------------------------------- a group by name

    mod group_by_name {
        use super::*;
        use crate::groups::testing::{member, profile};
        use commands::testing::Call;
        use russel_protocol::udp::messages::FoundGroup;

        fn named(name: &str) -> Lookup {
            Lookup::GroupNamed(events::GroupName::of(name))
        }

        fn builders() -> Uuid {
            Uuid::from_bytes([0xB1; 16])
        }

        fn home() -> Uuid {
            Uuid::from_bytes([0xB2; 16])
        }

        fn dancers() -> Uuid {
            Uuid::from_bytes([0xD1; 16])
        }

        fn group(id: Uuid, name: &str) -> FoundGroup {
            FoundGroup {
                id,
                name: name.to_string(),
                members: 3,
            }
        }

        /// What the grid's search for `build` gives.
        fn both() -> Vec<FoundGroup> {
            vec![group(builders(), "Builders"), group(home(), "Home Builders")]
        }

        fn found(id: Uuid, name: &str) -> Option<events::Outcome> {
            Some(Ok(Found::Group(events::Group::new(id, name))))
        }

        /// The searches for groups the stand-in grid was asked for since
        /// the last look: the query and the text.
        fn group_searches(bot: &mut Bot) -> Vec<(Uuid, String)> {
            let find = |call: Call| match call {
                Call::FindGroup(query, text) => Some((query, text)),
                _ => None,
            };
            asked(bot).into_iter().filter_map(find).collect()
        }

        /// The one search for groups the stand-in grid was asked for.
        fn one_search(bot: &mut Bot) -> Uuid {
            let searched = group_searches(bot);
            let [(query, _)] = searched[..] else {
                panic!("one search: {searched:?}")
            };
            query
        }

        /// The reason the one lookup the handler asks about failed for.
        fn failed(got: &Recording) -> String {
            let [Some(Err(reason))] = &got.seen().looked_up[..] else {
                panic!("failed: {:?}", got.seen().looked_up)
            };
            reason.clone()
        }

        /// A bot whose avatar is in these groups.
        fn in_groups(groups: &[(Uuid, &str)]) -> (Bot, Recording) {
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            let list = groups.iter().map(|(id, name)| member(*id, name, 0, true)).collect();
            hear(&mut bot, SessionEvent::Groups(list));
            asked(&mut bot);
            (bot, got)
        }

        #[test]
        fn a_name_the_grid_finds() {
            // Scenarios "A name the grid finds" of "The lookup of a group"
            // and "A group looked up by name for a handler" of "Looking a
            // value up".
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("builders"), now);
            let searched = group_searches(&mut bot);
            assert_eq!(searched.len(), 1, "{searched:?}");
            assert_eq!(searched[0].1, "builders");
            assert_eq!(got.seen().looked_up, [None], "still asking");
            assert_eq!(bot.next_deadline(), Some(now + msglog::NAME_WAIT));
            got.nexts();
            bot.groups_found(searched[0].0, &both(), now + Duration::from_secs(1));
            assert!(got.nexts() > 0, "the handler is asked for its next step");
            assert_eq!(got.seen().looked_up, [found(builders(), "Builders")]);
            assert_eq!(bot.next_deadline(), None);
            // Its name is kept with what the grid told, and the other group
            // of the answer is not.
            assert_eq!(bot.told.groups.get(&builders()).map(String::as_str), Some("Builders"));
            assert!(!bot.told.groups.contains_key(&home()));
        }

        #[test]
        fn a_group_of_the_avatars_is_found_at_once() {
            // Scenarios "A group of the avatar's" and "A UUID the bot has the
            // name of".
            let now = Instant::now();
            let (mut bot, got) = in_groups(&[(dancers(), "Dancers")]);
            got.look_up(named("dancers"));
            got.look_up(Lookup::Group(dancers()));
            got.ask_lookups(&[named("dancers"), Lookup::Group(dancers())]);
            got.ask_groups(&["dancers", "builders"], &[dancers(), builders()]);
            pass(&mut bot, now);
            assert_eq!(asked(&mut bot), [], "the grid is asked nothing");
            let seen = got.seen();
            assert_eq!(
                seen.looked_up,
                [found(dancers(), "Dancers"), Some(Ok(Found::Name("Dancers".to_string())))]
            );
            // The view has it by name and by UUID, and nothing else.
            let dancing = events::Group::new(dancers(), "Dancers");
            assert_eq!(seen.groups_named, [Some(dancing.clone()), None]);
            assert_eq!(seen.groups_of, [Some(dancing), None]);
        }

        #[test]
        fn a_group_named_in_a_profile_is_found_at_once() {
            // Scenario "A group named in a profile".
            let now = Instant::now();
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            hear_at(&mut bot, SessionEvent::GroupProfile(profile(builders(), "Builders", 0, false)), now);
            asked(&mut bot);
            got.look_up(named("Builders"));
            got.ask_lookups(&[named("builders")]);
            got.ask_groups(&["builders"], &[builders()]);
            pass(&mut bot, now);
            assert_eq!(asked(&mut bot), [], "the grid is asked nothing");
            assert_eq!(got.seen().looked_up, [found(builders(), "Builders")]);
            let built = events::Group::new(builders(), "Builders");
            assert_eq!(got.seen().groups_named, [Some(built.clone())]);
            assert_eq!(got.seen().groups_of, [Some(built)]);
        }

        #[test]
        fn a_group_found_before_is_found_at_once() {
            // Scenario "Found before".
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("builders"), now);
            let query = one_search(&mut bot);
            bot.groups_found(query, &both(), now);
            assert_eq!(got.seen().looked_up, [found(builders(), "Builders")]);
            let later = now + Duration::from_secs(60);
            pass(&mut bot, later);
            got.look_up(named("BUILDERS"));
            got.ask_groups(&["builders"], &[]);
            pass(&mut bot, later);
            assert_eq!(group_searches(&mut bot), [], "the grid is asked nothing");
            assert_eq!(got.seen().looked_up, [found(builders(), "Builders")]);
            assert_eq!(got.seen().groups_named, [Some(events::Group::new(builders(), "Builders"))]);
        }

        #[test]
        fn a_group_found_in_the_second_message() {
            // Scenarios "Found in the second message" of "The lookup of a
            // group" and "An answer in two messages" of "Searching the grid
            // for groups".
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("builders"), now);
            let query = one_search(&mut bot);
            let first = now + Duration::from_millis(100);
            bot.groups_found(query, &[group(home(), "Home Builders")], first);
            assert_eq!(got.seen().looked_up, [None], "the search goes on");
            assert_eq!(bot.next_deadline(), Some(first + GROUP_SEARCH_SETTLE));
            bot.groups_found(query, &[group(builders(), "Builders")], first + Duration::from_millis(50));
            assert_eq!(got.seen().looked_up, [found(builders(), "Builders")]);
            assert_eq!(bot.next_deadline(), None);
        }

        #[test]
        fn a_uuid_the_bot_asks_for() {
            // Scenario "A UUID the bot asks for": by UUID the lookup is that
            // of the group's name.
            let now = Instant::now();
            let (mut bot, got) = looking_up(Lookup::Group(builders()), now);
            got.ask_groups(&[], &[builders()]);
            assert_eq!(asked(&mut bot), [Call::GroupProfile(builders())]);
            hear_at(&mut bot, SessionEvent::GroupProfile(profile(builders(), "Builders", 0, false)), now);
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Name("Builders".to_string())))]);
            assert_eq!(got.seen().groups_of, [Some(events::Group::new(builders(), "Builders"))]);
        }

        #[test]
        fn one_search_for_two_handlers() {
            // Scenario "One search for two".
            let now = Instant::now();
            let (first, first_got) = recording("first", &["im:avatar"]);
            let (second, second_got) = recording("second", &["im:avatar"]);
            let mut bot = bot_with(full(), vec![first, second]);
            bot.grid = Some(commands::testing::FakeGrid::default());
            for got in [&first_got, &second_got] {
                got.look_up(named("builders"));
                got.ask_lookups(&[named("Builders")]);
            }
            pass(&mut bot, now);
            let query = one_search(&mut bot);
            bot.groups_found(query, &both(), now);
            for got in [&first_got, &second_got] {
                assert_eq!(got.seen().looked_up, [found(builders(), "Builders")]);
            }
        }

        #[test]
        fn nothing_found() {
            // Scenarios "Nothing found" of "A group lookup that fails" and
            // "No group of that name" of "Looking a value up".
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("no such club"), now);
            let query = one_search(&mut bot);
            got.nexts();
            bot.groups_found(query, &[], now);
            assert!(got.nexts() > 0, "the handler is asked for its next step");
            assert!(failed(&got).contains("no group named `no such club`"), "{}", failed(&got));
            assert_eq!(bot.next_deadline(), None);
        }

        #[test]
        fn part_of_a_name() {
            // Scenario "Part of a name".
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("build"), now);
            let query = one_search(&mut bot);
            let answered = now + Duration::from_millis(200);
            bot.groups_found(query, &both(), answered);
            assert_eq!(got.seen().looked_up, [None]);
            assert_eq!(bot.next_deadline(), Some(answered + GROUP_SEARCH_SETTLE));
            pass(&mut bot, answered + GROUP_SEARCH_SETTLE - Duration::from_millis(1));
            assert_eq!(got.seen().looked_up, [None]);
            got.nexts();
            pass(&mut bot, answered + GROUP_SEARCH_SETTLE);
            assert!(got.nexts() > 0);
            assert!(failed(&got).contains("no group named `build`"), "{}", failed(&got));
            // An empty answer after one with groups is no answer of its own.
            let (mut bot, got) = looking_up(named("build"), now);
            let query = one_search(&mut bot);
            bot.groups_found(query, &both(), now);
            bot.groups_found(query, &[], now);
            assert_eq!(got.seen().looked_up, [None]);
        }

        #[test]
        fn two_of_the_avatars_groups_with_one_name() {
            // Scenario "Two of the avatar's groups with one name".
            let now = Instant::now();
            let friends = [(Uuid::from_bytes([0xF1; 16]), "Friends"), (Uuid::from_bytes([0xF2; 16]), "friends")];
            let (mut bot, got) = in_groups(&friends);
            got.look_up(named("FRIENDS"));
            got.ask_lookups(&[named("friends")]);
            got.ask_groups(&["friends"], &[]);
            pass(&mut bot, now);
            assert_eq!(asked(&mut bot), [], "the grid is asked nothing");
            assert_eq!(failed(&got), "2 of the avatar's groups are named `friends`");
            assert_eq!(got.seen().groups_named, [None]);
        }

        #[test]
        fn two_of_one_name_in_the_answer() {
            // Scenario "Two of one name in the answer".
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("friends"), now);
            let query = one_search(&mut bot);
            let two = [
                group(Uuid::from_bytes([0xF1; 16]), "Friends"),
                group(Uuid::from_bytes([0xF2; 16]), "FRIENDS "),
            ];
            bot.groups_found(query, &two, now);
            assert_eq!(failed(&got), "2 groups are named `friends`");
            assert!(bot.told.groups.is_empty());
        }

        #[test]
        fn a_uuid_that_is_no_groups() {
            // Scenario "A UUID that is no group's".
            let now = Instant::now();
            let (mut bot, got) = looking_up(Lookup::Group(jane_id()), now);
            assert_eq!(asked(&mut bot), [Call::GroupProfile(jane_id())]);
            pass(&mut bot, now + msglog::NAME_WAIT - Duration::from_millis(1));
            assert_eq!(got.seen().looked_up, [None]);
            pass(&mut bot, now + msglog::NAME_WAIT);
            assert_eq!(failed(&got), lookups::too_late(msglog::NAME_WAIT));
        }

        #[test]
        fn no_answer() {
            // Scenario "No answer", and a search that no longer waits is
            // forgotten.
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("builders"), now);
            let query = one_search(&mut bot);
            pass(&mut bot, now + msglog::NAME_WAIT);
            assert_eq!(failed(&got), lookups::too_late(msglog::NAME_WAIT));
            assert!(bot.group_searches.is_empty());
            bot.groups_found(query, &both(), now + msglog::NAME_WAIT);
            assert_eq!(failed(&got), lookups::too_late(msglog::NAME_WAIT));
            assert!(bot.told.groups.is_empty(), "an answer nobody waits for is dropped");
        }

        #[test]
        fn no_session() {
            // Scenario "No session".
            let now = Instant::now();
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.grid_mut().offline = true;
            got.look_up(named("builders"));
            got.ask_lookups(&[named("builders")]);
            pass(&mut bot, now);
            assert_eq!(failed(&got), "there is no session");
            assert_eq!(bot.next_deadline(), None, "nothing is waited for");
        }

        #[test]
        fn a_text_that_is_no_name() {
            // Scenario "A text that is no name".
            let now = Instant::now();
            for text in ["a".repeat(40), String::new()] {
                let (mut bot, got) = looking_up(named(&text), now);
                assert_eq!(named(&text), Lookup::GroupNamed(events::GroupName::NONE));
                assert_eq!(asked(&mut bot), [], "the grid is asked nothing");
                assert!(failed(&got).contains("no group's name"), "{}", failed(&got));
                assert_eq!(bot.next_deadline(), None);
            }
            // Before the session is looked for.
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.grid_mut().offline = true;
            got.look_up(named(""));
            got.ask_lookups(&[named("")]);
            pass(&mut bot, now);
            assert!(failed(&got).contains("no group's name"), "{}", failed(&got));
        }

        #[test]
        fn asked_again_for_a_later_event() {
            // Scenario "Asked again for a later event".
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("no such club"), now);
            let query = one_search(&mut bot);
            bot.groups_found(query, &[], now);
            assert!(matches!(&got.seen().looked_up[..], [Some(Err(_))]));
            let later = now + Duration::from_secs(60);
            got.look_up(named("no such club"));
            pass(&mut bot, later);
            assert_eq!(group_searches(&mut bot).len(), 1, "the grid's search is asked again");
        }

        #[test]
        fn an_answer_nobody_asked_for() {
            // Scenario "An answer nobody asked for" of "Searching the grid
            // for groups".
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("builders"), now);
            let query = one_search(&mut bot);
            let other = Uuid::from_bytes([0x99; 16]);
            bot.groups_found(other, &both(), now);
            assert_eq!(got.seen().looked_up, [None], "no search of the bot's is answered by it");
            assert!(bot.told.groups.is_empty());
            assert_eq!(bot.group_searches.len(), 1);
            // Nor through the session's event.
            hear_at(
                &mut bot,
                SessionEvent::GroupsFound {
                    query: other,
                    groups: both(),
                },
                now,
            );
            assert_eq!(got.seen().looked_up, [None]);
            // Its own answer still is.
            hear_at(&mut bot, SessionEvent::GroupsFound { query, groups: both() }, now);
            assert_eq!(got.seen().looked_up, [found(builders(), "Builders")]);
        }

        #[test]
        fn the_searches_are_forgotten_when_the_session_ends() {
            let now = Instant::now();
            let (mut bot, got) = looking_up(named("builders"), now);
            let query = one_search(&mut bot);
            bot.groups_found(query, &[group(home(), "Home Builders")], now);
            bot.drop_session();
            pass(&mut bot, now);
            assert_eq!(failed(&got), "the session was lost");
            assert!(bot.group_searches.is_empty());
            assert_eq!(bot.next_deadline().filter(|at| *at <= now + GROUP_SEARCH_SETTLE), None);
        }
    }

    // ------------------------------------------------- the avatars nearby

    mod nearby {
        use super::*;
        use crate::config::testing::rlv_on;
        use crate::handler::testing::Recording;

        /// An avatar the simulator has listed in the region, 50 metres
        /// from where the stand-in puts the bot's avatar.
        fn listed(id: Uuid) -> avatars::Seen {
            avatars::Seen {
                id,
                position: [60.0, 20.0],
                height: None,
                hidden: false,
            }
        }

        /// A bot with RLV on, on a stand-in simulator that has listed
        /// these avatars in the region, or has not listed them yet; and a
        /// recording handler that asks whether Jane Doe and John Roe are
        /// in the region whenever the bot calls it.
        fn among(avatars: &[Uuid], known: bool) -> (Bot, Recording) {
            let (mut bot, got) = recorded_by(rlv_on(), &["im:avatar"]);
            let grid = bot.grid_mut();
            grid.avatars = avatars.iter().copied().map(listed).collect();
            grid.avatars_known = known;
            got.ask_nearby(&[jane_id(), john_id()]);
            pass(&mut bot, Instant::now());
            (bot, got)
        }

        /// The same with Jane Doe in the region, listed, and a collar that
        /// holds these restrictions.
        fn held(held: &str) -> (Bot, Recording) {
            let (mut bot, got) = among(&[jane_id()], true);
            says(&mut bot, &collar(), held);
            pass(&mut bot, Instant::now());
            (bot, got)
        }

        /// What the handler was told of Jane Doe and of John Roe.
        fn told(got: &Recording) -> Vec<Option<bool>> {
            got.seen().nearby
        }

        #[test]
        fn someone_in_the_region() {
            // Scenario "Someone in the region" of "What a handler can ask
            // the bot": Jane Doe is here, John Roe in another region.
            let (mut bot, got) = among(&[jane_id()], true);
            hear(&mut bot, janes("hi"));
            assert_eq!(got.events().len(), 1);
            assert_eq!(told(&got), [Some(true), Some(false)]);
        }

        #[test]
        fn the_region_not_listed_yet() {
            let (mut bot, got) = among(&[jane_id()], false);
            assert_eq!(told(&got), [None, None]);
            // Once the simulator has listed them.
            bot.grid_mut().avatars_known = true;
            pass(&mut bot, Instant::now());
            assert_eq!(told(&got), [Some(true), Some(false)]);
        }

        #[test]
        fn hidden_by_rlv() {
            // Scenario "Hidden by RLV" of "What a handler can ask the bot",
            // and "The nearby list held" of "The avatars nearby as a list".
            let (_, got) = held("@shownearby=n");
            assert_eq!(told(&got), [None, None]);
            // Scenario "How many, not known": nor how many there are.
            assert_eq!(got.seen().nearby_count, None);
        }

        #[test]
        fn alone_in_the_region() {
            // Scenario "Alone in the region" of "What a handler can ask the
            // bot": the list names none but the bot's own.
            let (mut bot, got) = among(&[], true);
            assert_eq!(got.seen().nearby_count, Some(0));
            // Jane Doe arrives and the simulator lists her.
            bot.grid_mut().avatars = vec![listed(jane_id())];
            pass(&mut bot, Instant::now());
            assert_eq!(got.seen().nearby_count, Some(1));
            // Before the simulator has listed the region there is no count.
            bot.grid_mut().avatars_known = false;
            pass(&mut bot, Instant::now());
            assert_eq!(got.seen().nearby_count, None);
        }

        #[test]
        fn a_teleport_under_way() {
            let (mut bot, got) = among(&[jane_id()], true);
            let _answer = send(&mut bot, "tp\t128\t128\t25\tHome");
            pass(&mut bot, Instant::now());
            assert!(asked(&mut bot).contains(&commands::testing::Call::Teleport("Home".to_string(), [128.0, 128.0, 25.0])));
            assert_eq!(told(&got), [None, None], "the region left is not read");
        }

        #[test]
        fn a_session_that_is_lost() {
            let (mut bot, got) = among(&[jane_id()], true);
            bot.grid_mut().offline = true;
            pass(&mut bot, Instant::now());
            assert_eq!(told(&got), [None, None]);
        }

        #[test]
        fn one_hidden_avatar_hides_the_list() {
            // Scenario "One hidden avatar".
            let (mut bot, got) = among(&[jane_id(), john_id()], true);
            says(&mut bot, &collar(), &format!("@shownames=n,shownames:{}=add", jane_id()));
            pass(&mut bot, Instant::now());
            assert_eq!(told(&got), [None, None]);
        }

        #[test]
        fn nobody_hidden() {
            // Scenario "Nobody hidden".
            let (_, got) = held(&format!("@shownames=n,shownames:{}=add", jane_id()));
            assert_eq!(told(&got), [Some(true), Some(false)]);
        }

        #[test]
        fn nobody_there_to_hide() {
            // Scenario "Nobody there to hide": the list is known, empty.
            let (mut bot, got) = among(&[], true);
            says(&mut bot, &collar(), "@shownametags=n");
            pass(&mut bot, Instant::now());
            assert_eq!(told(&got), [Some(false), Some(false)]);
        }

        #[test]
        fn hidden_once_someone_arrives() {
            // Scenario "Hidden once someone arrives".
            let (mut bot, got) = among(&[], true);
            says(&mut bot, &collar(), "@shownames=n");
            pass(&mut bot, Instant::now());
            assert_eq!(told(&got), [Some(false), Some(false)]);
            bot.grid_mut().avatars = vec![listed(john_id())];
            pass(&mut bot, Instant::now());
            assert_eq!(told(&got), [None, None]);
        }

        #[test]
        fn rlv_off_hides_nothing() {
            // Scenario "RLV off".
            let (mut bot, got) = held("@shownearby=n,shownames=n");
            assert_eq!(told(&got), [None, None]);
            ok(&mut bot, "rlv\tmode\toff");
            pass(&mut bot, Instant::now());
            assert_eq!(told(&got), [Some(true), Some(false)]);
        }

        #[test]
        fn the_minimap_hides_nothing() {
            // Scenario "The minimap".
            let (_, got) = held("@showminimap=n");
            assert_eq!(told(&got), [Some(true), Some(false)]);
        }

        // ------------------------------------------------------ the lookup

        /// `among`, with the handler having the bot look the list up and
        /// asking what came of it.
        fn looking(avatars: &[Uuid], known: bool, now: Instant) -> (Bot, Recording) {
            let (mut bot, got) = among(avatars, known);
            asked(&mut bot);
            got.look_up(Lookup::Nearby);
            got.ask_lookups(&[Lookup::Nearby]);
            pass(&mut bot, now);
            (bot, got)
        }

        #[test]
        fn the_avatars_nearby_looked_up_for_a_handler() {
            // Scenario "The avatars nearby looked up for a handler" of
            // "Looking a value up", and "Nothing asked" of "The lookup of
            // the avatars nearby".
            let now = Instant::now();
            let (mut bot, got) = looking(&[jane_id()], false, now);
            assert_eq!(got.seen().looked_up, [None], "still asking");
            assert_eq!(told(&got), [None, None]);
            assert_eq!(asked(&mut bot), [], "nothing is asked of the simulator");
            assert_eq!(bot.next_deadline(), Some(now + msglog::NAME_WAIT));
            got.nexts();
            bot.grid_mut().avatars_known = true;
            pass(&mut bot, now + Duration::from_secs(1));
            assert!(got.nexts() > 0, "the handler is asked for its next step");
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            assert_eq!(told(&got), [Some(true), Some(false)]);
            assert_eq!(bot.next_deadline(), None);
            assert_eq!(asked(&mut bot), []);
        }

        #[test]
        fn the_avatars_listed_already_are_told_at_once() {
            let now = Instant::now();
            let (bot, got) = looking(&[jane_id()], true, now);
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            assert_eq!(bot.next_deadline(), None);
        }

        #[test]
        fn the_avatars_nearby_under_a_restriction_fail_at_once() {
            // Scenario "The avatars nearby under a restriction".
            let now = Instant::now();
            let (mut bot, got) = held("@shownearby=n");
            got.look_up(Lookup::Nearby);
            got.ask_lookups(&[Lookup::Nearby]);
            pass(&mut bot, now);
            let why = "RLV hides the avatars nearby (shownearby)".to_string();
            assert_eq!(got.seen().looked_up, [Some(Err(why))]);
            assert_eq!(bot.next_deadline(), None, "nothing is waited for");
        }

        #[test]
        fn the_list_that_does_not_come_has_failed() {
            // Scenario "The list does not come" of "The lookup of the
            // avatars nearby".
            let now = Instant::now();
            let (mut bot, got) = looking(&[jane_id()], false, now);
            got.nexts();
            pass(&mut bot, now + msglog::NAME_WAIT - Duration::from_millis(1));
            assert_eq!(got.seen().looked_up, [None]);
            pass(&mut bot, now + msglog::NAME_WAIT);
            assert!(got.nexts() > 0);
            assert_eq!(got.seen().looked_up, [Some(Err(lookups::too_late(msglog::NAME_WAIT)))]);
            assert_eq!(asked(&mut bot), [], "nothing was asked of the simulator");
        }

        #[test]
        fn a_list_that_comes_with_a_hidden_avatar_fails_the_lookup() {
            let now = Instant::now();
            let (mut bot, got) = looking(&[jane_id()], false, now);
            says(&mut bot, &collar(), "@shownames=n");
            pass(&mut bot, now);
            assert_eq!(got.seen().looked_up, [None], "nobody is hidden in no list");
            bot.grid_mut().avatars_known = true;
            pass(&mut bot, now + Duration::from_secs(1));
            let why = "RLV hides the avatars nearby (shownames)".to_string();
            assert_eq!(got.seen().looked_up, [Some(Err(why))]);
        }

        #[test]
        fn a_lookup_of_the_avatars_nearby_fails_when_the_session_is_lost() {
            let now = Instant::now();
            let (mut bot, got) = looking(&[jane_id()], false, now);
            bot.drop_session();
            pass(&mut bot, now);
            assert_eq!(got.seen().looked_up, [Some(Err("the session was lost".to_string()))]);
        }

        #[test]
        fn a_list_found_in_one_region_is_not_told_after_an_arrival() {
            // Scenario "The next region" as far as the bot goes: the list
            // found before the teleport is no answer within `NAME_WAIT`.
            let now = Instant::now();
            let (mut bot, got) = looking(&[jane_id()], true, now);
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            // The avatar has arrived in another region.
            bot.grid_mut().avatars_known = false;
            got.look_up(Lookup::Nearby);
            pass(&mut bot, now + Duration::from_secs(2));
            assert_eq!(got.seen().looked_up, [None], "the bot is still asking");
            // The list of that region answers it.
            let grid = bot.grid_mut();
            grid.avatars = vec![listed(john_id())];
            grid.avatars_known = true;
            pass(&mut bot, now + Duration::from_secs(3));
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            assert_eq!(told(&got), [Some(false), Some(true)]);
        }

        // ------------------------------------- avatars that come and go

        fn ann() -> Uuid {
            Uuid::from_bytes([0xa1; 16])
        }

        /// A bot with RLV on, on a stand-in simulator that lists these
        /// avatars in the region, and a handler that records the
        /// `avatar` events. The bot has looked once: that list was the
        /// first of the stay.
        fn watching(avatars: &[Uuid]) -> (Bot, Recording) {
            let (mut bot, got) = recorded_by(rlv_on(), &["avatar:arrived", "avatar:left"]);
            let grid = bot.grid_mut();
            grid.avatars = avatars.iter().copied().map(listed).collect();
            grid.avatars_known = true;
            looks(&mut bot, None);
            (bot, got)
        }

        /// The stand-in lists these avatars now, and the bot looks.
        fn lists(bot: &mut Bot, avatars: &[Uuid]) {
            bot.grid_mut().avatars = avatars.iter().copied().map(listed).collect();
            looks(bot, None);
        }

        /// The `avatar` events the handler was handed since the last
        /// call: the name and the avatar of each, in the order they came.
        fn came(got: &Recording) -> Vec<(&'static str, Uuid)> {
            got.events()
                .iter()
                .map(|event| match event {
                    events::Event::Nearby(change) => (event.name(), change.avatar.uuid),
                    other => panic!("not an `avatar` event: {}", other.name()),
                })
                .collect()
        }

        const ARRIVED: &str = "avatar:arrived";
        const LEFT: &str = "avatar:left";

        #[test]
        fn someone_arrives_and_leaves() {
            // Scenarios "Someone arrives" and "Someone leaves".
            let (mut bot, got) = watching(&[]);
            assert_eq!(came(&got), []);
            lists(&mut bot, &[jane_id()]);
            assert_eq!(came(&got), [(ARRIVED, jane_id())]);
            // A look at the same list fires nothing again.
            looks(&mut bot, None);
            assert_eq!(came(&got), []);
            lists(&mut bot, &[]);
            assert_eq!(came(&got), [(LEFT, jane_id())]);
        }

        #[test]
        fn two_at_once_in_the_order_of_their_uuids() {
            // Scenario "Two at once".
            let (mut bot, got) = watching(&[]);
            lists(&mut bot, &[john_id(), jane_id()]);
            assert_eq!(came(&got), [(ARRIVED, jane_id()), (ARRIVED, john_id())]);
            // The leavings of a look before its arrivals.
            lists(&mut bot, &[ann()]);
            assert_eq!(came(&got), [(LEFT, jane_id()), (LEFT, john_id()), (ARRIVED, ann())]);
        }

        #[test]
        fn far_away_arrives_and_the_same_avatars_elsewhere_do_not() {
            // Scenarios "Far away" and "Nothing changed".
            let (mut bot, got) = watching(&[john_id()]);
            let far = avatars::Seen {
                id: jane_id(),
                position: [250.0, 250.0],
                height: Some(3000.0),
                hidden: false,
            };
            bot.grid_mut().avatars = vec![listed(john_id()), far];
            looks(&mut bot, None);
            assert_eq!(came(&got), [(ARRIVED, jane_id())]);
            bot.grid_mut().avatars = [jane_id(), john_id()]
                .into_iter()
                .enumerate()
                .map(|(at, id)| avatars::Seen {
                    id,
                    position: [10.0 * at as f32, 5.0],
                    height: Some(22.0),
                    hidden: false,
                })
                .collect();
            looks(&mut bot, None);
            assert_eq!(came(&got), []);
        }

        #[test]
        fn the_bots_own_avatar_fires_nothing() {
            // Scenario "The bot's own avatar": the stand-in lists it, as a
            // session never does.
            let (mut bot, got) = watching(&[]);
            let own = bot.grid_mut().own;
            lists(&mut bot, &[own, jane_id()]);
            assert_eq!(came(&got), [(ARRIVED, jane_id())]);
            lists(&mut bot, &[jane_id()]);
            assert_eq!(came(&got), []);
        }

        #[test]
        fn an_avatar_carries_the_names_the_bot_knows() {
            // Scenario "Names".
            let (mut bot, got) = watching(&[]);
            let names = names::Names {
                legacy: "Jane Doe".to_string(),
                display: "JD".to_string(),
            };
            bot.names_resolved(vec![(jane_id(), names)], Vec::new(), Instant::now());
            lists(&mut bot, &[jane_id()]);
            lists(&mut bot, &[jane_id(), ann()]);
            let avatars: Vec<events::Avatar> = got
                .events()
                .into_iter()
                .map(|event| match event {
                    events::Event::Nearby(change) => change.avatar,
                    other => panic!("{}", other.name()),
                })
                .collect();
            let [jane, ann_poe] = &avatars[..] else {
                panic!("{avatars:?}");
            };
            assert_eq!((jane.uuid, jane.name.as_deref()), (jane_id(), Some("Jane Doe")));
            assert_eq!(jane.display_name.as_deref(), Some("JD"));
            assert_eq!((ann_poe.uuid, ann_poe.name.as_deref()), (ann(), None));
            assert_eq!(ann_poe.display_name, None);
            // Nothing is looked up for the event itself.
            assert_eq!(name_lookups(&mut bot), Vec::<Uuid>::new());
        }

        // ------------------------------- avatars already in a region

        #[test]
        fn the_first_list_after_a_login_fires_nothing() {
            // Scenario "After a login".
            let (mut bot, got) = watching(&[jane_id()]);
            assert_eq!(came(&got), []);
            lists(&mut bot, &[jane_id(), john_id()]);
            assert_eq!(came(&got), [(ARRIVED, john_id())]);
        }

        #[test]
        fn another_region_starts_anew_and_so_does_a_return() {
            // Scenarios "To another region" and "Back again".
            let (mut bot, got) = watching(&[jane_id()]);
            hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
            bot.grid_mut().avatars_known = false;
            looks(&mut bot, None);
            hear(&mut bot, SessionEvent::RegionEntered("Home".to_string()));
            bot.grid_mut().avatars_known = true;
            lists(&mut bot, &[john_id()]);
            assert_eq!(came(&got), [], "neither Jane Doe left nor John Roe arrived");
            hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
            hear(&mut bot, SessionEvent::RegionEntered("Target".to_string()));
            lists(&mut bot, &[jane_id()]);
            assert_eq!(came(&got), []);
            // The stay goes on from there.
            lists(&mut bot, &[]);
            assert_eq!(came(&got), [(LEFT, jane_id())]);
        }

        #[test]
        fn a_region_entered_in_the_pass_of_its_list_fires_nothing() {
            // The hand-over and the new simulator's first list in one
            // pass: the look after it sees no unknown list between them.
            let (mut bot, got) = watching(&[jane_id()]);
            bot.grid_mut().avatars = vec![listed(john_id())];
            hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
            hear(&mut bot, SessionEvent::RegionEntered("Home".to_string()));
            looks(&mut bot, None);
            assert_eq!(came(&got), []);
            // Nor does `RegionEntered` alone, as after a crossing.
            bot.grid_mut().avatars = vec![listed(ann())];
            hear(&mut bot, SessionEvent::RegionEntered("Target".to_string()));
            looks(&mut bot, None);
            assert_eq!(came(&got), []);
        }

        #[test]
        fn a_lost_session_fires_no_leaving_and_the_next_login_no_arrival() {
            // Scenario "Session lost".
            let (mut bot, got) = watching(&[jane_id()]);
            hear(&mut bot, SessionEvent::Lost("kicked".to_string()));
            bot.grid_mut().offline = true;
            looks(&mut bot, None);
            assert_eq!(came(&got), []);
            // The next login, with Jane Doe still there and Ann Poe, who
            // came meanwhile: the first list of the stay.
            bot.grid_mut().offline = false;
            lists(&mut bot, &[jane_id(), ann()]);
            assert_eq!(came(&got), []);
            lists(&mut bot, &[jane_id(), john_id(), ann()]);
            assert_eq!(came(&got), [(ARRIVED, john_id())]);
        }

        #[test]
        fn a_dropped_session_alone_forgets_the_list() {
            let (mut bot, got) = watching(&[jane_id()]);
            bot.drop_session();
            lists(&mut bot, &[john_id()]);
            assert_eq!(came(&got), []);
        }

        #[test]
        fn nothing_fires_before_the_first_list() {
            // Scenario "Before the first list": the simulator has described
            // Jane Doe and has not listed the region's avatars.
            let (mut bot, got) = recorded_by(rlv_on(), &["avatar:arrived", "avatar:left"]);
            let grid = bot.grid_mut();
            grid.avatars = vec![listed(jane_id())];
            grid.avatars_known = false;
            looks(&mut bot, None);
            assert_eq!(came(&got), []);
            bot.grid_mut().avatars_known = true;
            looks(&mut bot, None);
            assert_eq!(came(&got), [], "the list that comes is the first");
            lists(&mut bot, &[]);
            assert_eq!(came(&got), [(LEFT, jane_id())]);
        }

        #[test]
        fn a_teleport_inside_the_region_starts_nothing_anew() {
            // Scenario "Inside the region".
            let (mut bot, got) = watching(&[]);
            let _answer = send(&mut bot, "tp\t10\t10\t25");
            pass(&mut bot, Instant::now());
            assert!(!bot.grid_mut().avatars_known, "the stand-in is not present");
            lists(&mut bot, &[jane_id()]);
            assert_eq!(came(&got), [], "nothing while the teleport is under way");
            // It has ended, in the same region.
            bot.grid_mut().avatars_known = true;
            looks(&mut bot, None);
            assert_eq!(came(&got), [(ARRIVED, jane_id())]);
        }

        // ------------------------------------------------------- under RLV

        #[test]
        fn nothing_fires_while_the_list_is_hidden_and_what_came_fires_after() {
            // Scenarios "Hidden" and "Shown again".
            let (mut bot, got) = watching(&[]);
            says(&mut bot, &collar(), "@shownearby=n");
            lists(&mut bot, &[jane_id()]);
            assert_eq!(came(&got), []);
            says(&mut bot, &collar(), "@shownearby=y");
            looks(&mut bot, None);
            assert_eq!(came(&got), [(ARRIVED, jane_id())]);
            // And a leaving under it fires once the list is known again.
            says(&mut bot, &collar(), "@shownearby=n");
            lists(&mut bot, &[]);
            assert_eq!(came(&got), []);
            says(&mut bot, &collar(), "@shownearby=y");
            looks(&mut bot, None);
            assert_eq!(came(&got), [(LEFT, jane_id())]);
        }

        #[test]
        fn come_and_gone_under_the_restriction_fires_nothing() {
            // Scenario "Come and gone meanwhile".
            let (mut bot, got) = watching(&[]);
            says(&mut bot, &collar(), "@shownearby=n");
            lists(&mut bot, &[jane_id()]);
            lists(&mut bot, &[]);
            says(&mut bot, &collar(), "@shownearby=y");
            looks(&mut bot, None);
            assert_eq!(came(&got), []);
        }

        #[test]
        fn a_region_arrived_in_under_the_restriction_has_its_first_list_later() {
            // Scenario "Arrived under the restriction".
            let (mut bot, got) = watching(&[ann()]);
            says(&mut bot, &collar(), "@shownearby=n");
            hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
            hear(&mut bot, SessionEvent::RegionEntered("Home".to_string()));
            lists(&mut bot, &[jane_id()]);
            says(&mut bot, &collar(), "@shownearby=y");
            looks(&mut bot, None);
            assert_eq!(came(&got), [], "nothing for Jane Doe, nor for Ann Poe left behind");
            lists(&mut bot, &[jane_id(), john_id()]);
            assert_eq!(came(&got), [(ARRIVED, john_id())]);
        }

        #[test]
        fn one_hidden_avatar_holds_back_the_events_of_the_others() {
            // Scenario "One hidden avatar": Jane Doe is an exception.
            let (mut bot, got) = watching(&[]);
            says(&mut bot, &collar(), &format!("@shownames=n,shownames:{}=add", jane_id()));
            lists(&mut bot, &[jane_id()]);
            assert_eq!(came(&got), [(ARRIVED, jane_id())], "Jane Doe arrives");
            lists(&mut bot, &[jane_id(), john_id()]);
            assert_eq!(came(&got), [], "John Roe arrives");
            lists(&mut bot, &[john_id()]);
            assert_eq!(came(&got), [], "Jane Doe leaves");
            lists(&mut bot, &[]);
            assert_eq!(came(&got), [(LEFT, jane_id())], "John Roe leaves");
        }

        #[test]
        fn the_override_exempts_nothing() {
            // Scenario "Override exempts nothing".
            let (mut bot, got) = watching(&[]);
            says(&mut bot, &collar(), "@shownearby=n");
            ok(&mut bot, "rlv\tmode\toverride");
            lists(&mut bot, &[jane_id()]);
            assert_eq!(came(&got), []);
        }

        #[test]
        fn rlv_off_hides_no_arrival() {
            // Scenario "RLV off".
            let (mut bot, got) = watching(&[]);
            says(&mut bot, &collar(), "@shownearby=n,shownames=n");
            ok(&mut bot, "rlv\tmode\toff");
            lists(&mut bot, &[jane_id()]);
            assert_eq!(came(&got), [(ARRIVED, jane_id())]);
        }
    }

    // ------------------------------------- the elements of the kept lists

    mod kept_lists {
        use super::*;
        use crate::config::testing::rlv_on;
        use crate::events::{Avatar, Found, Group, Lookup};
        use russel_protocol::friends::Friends;

        fn sam_id() -> Uuid {
            Uuid::from_bytes([0x05; 16])
        }

        fn names(legacy: &str, display: &str) -> names::Names {
            names::Names {
                legacy: legacy.to_string(),
                display: display.to_string(),
            }
        }

        /// Jane Doe with the names the grid gives her.
        fn jane_named() -> Avatar {
            Avatar::new(jane_id(), "", Some(&names("Jane Doe", "JD")))
        }

        /// An avatar of whom the bot has the UUID alone.
        fn unnamed(id: Uuid) -> Avatar {
            Avatar::new(id, "", None)
        }

        /// The grid has given the bot Jane Doe's names.
        fn knows_jane(bot: &mut Bot, now: Instant) {
            bot.names_resolved(vec![(jane_id(), names("Jane Doe", "JD"))], vec![], now);
        }

        fn listed(id: Uuid) -> avatars::Seen {
            avatars::Seen {
                id,
                position: [60.0, 20.0],
                height: None,
                hidden: false,
            }
        }

        /// A bot with RLV on whose stand-in simulator has listed these
        /// avatars in the region, and a recording handler.
        fn among(avatars: &[Uuid]) -> (Bot, Recording) {
            let (mut bot, got) = recorded_by(rlv_on(), &["im:avatar"]);
            let grid = bot.grid_mut();
            grid.avatars = avatars.iter().copied().map(listed).collect();
            grid.avatars_known = true;
            pass(&mut bot, Instant::now());
            (bot, got)
        }

        /// The handler has the bot look `lookup` up and asks what came of
        /// it.
        fn look(bot: &mut Bot, got: &Recording, lookup: Lookup, now: Instant) {
            got.look_up(lookup);
            got.ask_lookups(&[lookup]);
            pass(bot, now);
        }

        fn sorted(mut ids: Vec<Uuid>) -> Vec<Uuid> {
            ids.sort();
            ids
        }

        #[test]
        fn the_friends_themselves() {
            // Scenario "The friends themselves" of "What a handler can ask
            // the bot".
            let now = Instant::now();
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.grid_mut().friends = Friends::new(&[(jane_id(), 1), (sam_id(), 1)]);
            knows_jane(&mut bot, now);
            bot.service_handlers(now);
            assert_eq!(got.seen().friend_list, Some(vec![unnamed(sam_id()), jane_named()]));
        }

        #[test]
        fn three_friends_are_given_in_the_order_of_their_uuids() {
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            let (high, low) = (Uuid::from_bytes([0xF0; 16]), Uuid::from_bytes([0x01; 16]));
            bot.grid_mut().friends = Friends::new(&[(high, 1), (jane_id(), 1), (low, 1)]);
            bot.service_handlers(Instant::now());
            let given: Vec<Uuid> = got.seen().friend_list.unwrap().iter().map(|friend| friend.uuid).collect();
            assert_eq!(given, [low, jane_id(), high]);
        }

        #[test]
        fn the_groups_themselves() {
            // Scenario "The groups themselves".
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            let builders = in_builders(&mut bot);
            bot.service_handlers(Instant::now());
            assert_eq!(got.seen().group_list, Some(vec![Group::new(builders, "Builders")]));
        }

        #[test]
        fn the_lists_themselves_not_known() {
            // Scenario "The lists themselves, not known": the groups
            // before the grid has listed them, the friends without a
            // session, the avatars nearby under `shownearby`.
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.service_handlers(Instant::now());
            assert_eq!(got.seen().group_list, None);
            assert!(got.seen().friend_list.is_some());
            bot.grid_mut().offline = true;
            bot.service_handlers(Instant::now());
            assert_eq!(got.seen().friend_list, None);
            let (mut bot, got) = among(&[jane_id()]);
            assert_eq!(got.seen().nearby_list, Some(vec![unnamed(jane_id())]));
            says(&mut bot, &collar(), "@shownearby=n");
            pass(&mut bot, Instant::now());
            assert_eq!(got.seen().nearby_list, None);
        }

        #[test]
        fn an_avatar_nearby_is_given_with_the_names_learned_meanwhile() {
            let now = Instant::now();
            let (mut bot, got) = among(&[jane_id()]);
            assert_eq!(got.seen().nearby_list, Some(vec![unnamed(jane_id())]));
            knows_jane(&mut bot, now);
            bot.service_handlers(now);
            assert_eq!(got.seen().nearby_list, Some(vec![jane_named()]));
        }

        // ------------------------------------- the names of a kept list

        #[test]
        fn every_name_known_is_told_at_once() {
            // Scenario "Every name known" of "The names of a kept list".
            let now = Instant::now();
            let (mut bot, got) = among(&[jane_id()]);
            knows_jane(&mut bot, now);
            look(&mut bot, &got, Lookup::NearbyNames, now);
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            assert_eq!(testing::name_lookups(&mut bot), Vec::<Uuid>::new(), "the grid is asked nothing");
            assert_eq!(bot.next_deadline(), None);
        }

        #[test]
        fn some_names_lacking_are_asked_for_once() {
            // Scenario "Some names lacking", and "The names of the avatars
            // nearby looked up for a handler" of "Looking a value up".
            let now = Instant::now();
            let ids: Vec<Uuid> = (1..=5u8).map(|n| Uuid::from_bytes([n * 0x10; 16])).collect();
            let (mut bot, got) = among(&ids);
            let named = |n: usize| (ids[n], names(&format!("Avatar{n} Resident"), ""));
            bot.names_resolved(vec![named(0), named(1), named(2)], vec![], now);
            look(&mut bot, &got, Lookup::NearbyNames, now);
            assert_eq!(got.seen().looked_up, [None], "still asking");
            assert_eq!(sorted(testing::name_lookups(&mut bot)), [ids[3], ids[4]]);
            got.nexts();
            bot.names_resolved(vec![named(3)], vec![], now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [None], "one is still wanted");
            assert_eq!(testing::name_lookups(&mut bot), Vec::<Uuid>::new(), "asked once");
            bot.names_resolved(vec![named(4)], vec![], now + Duration::from_secs(1));
            assert!(got.nexts() > 0, "the handler is asked for its next step");
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            let given = got.seen().nearby_list.unwrap();
            assert!(given.iter().all(|avatar| avatar.name.is_some()), "{given:?}");
            assert_eq!(bot.next_deadline(), None);
        }

        #[test]
        fn an_avatar_the_grid_does_not_know_answers_the_lookup() {
            // Scenario "An avatar the grid does not know".
            let now = Instant::now();
            let gone = Uuid::from_bytes([0x66; 16]);
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.grid_mut().friends = Friends::new(&[(jane_id(), 1), (gone, 1)]);
            look(&mut bot, &got, Lookup::FriendNames, now);
            assert_eq!(sorted(testing::name_lookups(&mut bot)), sorted(vec![jane_id(), gone]));
            bot.names_resolved(vec![(jane_id(), names("Jane Doe", "JD"))], vec![gone], now);
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            assert_eq!(got.seen().friend_list, Some(vec![jane_named(), unnamed(gone)]));
        }

        #[test]
        fn a_name_that_does_not_come_fails_the_lookup() {
            // Scenario "A name that does not come", and "Names that do not
            // come" of "Looking a value up".
            let now = Instant::now();
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.grid_mut().friends = Friends::new(&[(jane_id(), 1), (sam_id(), 1)]);
            look(&mut bot, &got, Lookup::FriendNames, now);
            testing::name_lookups(&mut bot);
            knows_jane(&mut bot, now + Duration::from_secs(1));
            testing::names_failed(&mut bot, &[sam_id()], now + Duration::from_secs(2));
            got.nexts();
            pass(&mut bot, now + msglog::NAME_WAIT - Duration::from_millis(1));
            assert_eq!(got.seen().looked_up, [None]);
            assert_eq!(
                testing::name_lookups(&mut bot),
                Vec::<Uuid>::new(),
                "a failed name is not asked again meanwhile"
            );
            pass(&mut bot, now + msglog::NAME_WAIT);
            assert!(got.nexts() > 0);
            assert_eq!(got.seen().looked_up, [Some(Err(lookups::too_late(msglog::NAME_WAIT)))]);
            // The name that came is one the bot has.
            assert_eq!(got.seen().friend_list, Some(vec![unnamed(sam_id()), jane_named()]));
        }

        #[test]
        fn many_friends_are_asked_for_together() {
            // Scenario "Many friends".
            let now = Instant::now();
            let ids: Vec<Uuid> = (0..300u32).map(|n| Uuid::from_u128(0x1000 + u128::from(n))).collect();
            let list: Vec<(Uuid, i32)> = ids.iter().map(|id| (*id, 1)).collect();
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.grid_mut().friends = Friends::new(&list);
            look(&mut bot, &got, Lookup::FriendNames, now);
            assert_eq!(sorted(testing::name_lookups(&mut bot)), ids);
            let (first, last) = ids.split_at(299);
            let named = |ids: &[Uuid]| ids.iter().map(|id| (*id, names("Some Resident", ""))).collect();
            bot.names_resolved(named(first), vec![], now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [None]);
            bot.names_resolved(named(last), vec![], now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
        }

        #[test]
        fn the_next_event_finds_the_names() {
            // Scenario "The next event".
            let now = Instant::now();
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.grid_mut().friends = Friends::new(&[(jane_id(), 1)]);
            look(&mut bot, &got, Lookup::FriendNames, now);
            testing::name_lookups(&mut bot);
            knows_jane(&mut bot, now);
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            let later = now + Duration::from_secs(300);
            pass(&mut bot, later);
            look(&mut bot, &got, Lookup::FriendNames, later);
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            assert_eq!(testing::name_lookups(&mut bot), Vec::<Uuid>::new());
        }

        #[test]
        fn names_found_lately_are_asked_again_for_an_avatar_that_arrived() {
            let now = Instant::now();
            let (mut bot, got) = among(&[jane_id()]);
            knows_jane(&mut bot, now);
            look(&mut bot, &got, Lookup::NearbyNames, now);
            assert_eq!(got.seen().looked_up, [Some(Ok(Found::Listed))]);
            bot.grid_mut().avatars = vec![listed(jane_id()), listed(sam_id())];
            look(&mut bot, &got, Lookup::NearbyNames, now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [None], "Sam Poe's names are wanted");
            assert_eq!(testing::name_lookups(&mut bot), [sam_id()]);
        }

        #[test]
        fn the_names_of_a_list_the_bot_does_not_know_fail_at_once() {
            // Scenario "A list the bot does not know".
            let now = Instant::now();
            let (mut bot, got) = among(&[jane_id()]);
            says(&mut bot, &collar(), "@shownearby=n");
            look(&mut bot, &got, Lookup::NearbyNames, now);
            let why = "RLV hides the avatars nearby (shownearby)".to_string();
            assert_eq!(got.seen().looked_up, [Some(Err(why))]);
            assert_eq!(testing::name_lookups(&mut bot), Vec::<Uuid>::new());
            assert_eq!(bot.next_deadline(), None);
            // Nor without a session.
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.grid_mut().offline = true;
            look(&mut bot, &got, Lookup::FriendNames, now);
            assert_eq!(got.seen().looked_up, [Some(Err("there is no session".to_string()))]);
        }

        #[test]
        fn the_names_lookup_fails_when_the_session_is_lost() {
            let now = Instant::now();
            let (mut bot, got) = recorded_by(full(), &["im:avatar"]);
            bot.grid_mut().friends = Friends::new(&[(jane_id(), 1)]);
            look(&mut bot, &got, Lookup::FriendNames, now);
            bot.drop_session();
            pass(&mut bot, now);
            assert_eq!(got.seen().looked_up, [Some(Err("the session was lost".to_string()))]);
        }
    }

    mod objects {
        use super::*;
        use crate::commands::testing::Call;
        use crate::config::testing::rlv_on;
        use crate::events::{Described, Owner, Placement as Placed, Reach};
        use crate::handler::testing::Recording;
        use russel_protocol::session::{Placement as Told, Thing};
        use udp::messages::Properties;

        fn prim(n: u8) -> Uuid {
            Uuid::from_bytes([0x50 + n; 16])
        }

        fn club() -> Uuid {
            Uuid::from_bytes([0x6c; 16])
        }

        /// The bot's own avatar on the stand-in.
        fn own() -> Uuid {
            commands::testing::FakeGrid::default().own
        }

        /// Jane Doe's prim `n` in the world, this far from the avatar,
        /// named where `name` is given.
        fn seen(n: u8, distance: f32, name: Option<&str>) -> scan::Sighting {
            owned(n, distance, name, jane_id())
        }

        fn owned(n: u8, distance: f32, name: Option<&str>, owner: Uuid) -> scan::Sighting {
            scan::Sighting {
                object: prim(n),
                local_id: u32::from(n),
                distance,
                position: [0.0; 3],
                flags: 0,
                attachment: false,
                child: false,
                parent: None,
                properties: name.map(|name| Properties {
                    object: prim(n),
                    owner,
                    group: Uuid::nil(),
                    name: name.to_string(),
                    description: String::new(),
                }),
            }
        }

        /// Prim `n` worn by `wearer`, at its place.
        fn worn(n: u8, wearer: Uuid, distance: f32, name: &str) -> scan::Sighting {
            scan::Sighting {
                attachment: true,
                parent: Some(wearer),
                ..owned(n, distance, Some(name), wearer)
            }
        }

        /// A bot with RLV on, on a stand-in simulator that has described
        /// these prims, and a recording handler that asks for the objects
        /// nearby within these reaches whenever the bot calls it.
        fn around(sightings: Vec<scan::Sighting>, reaches: &[Reach]) -> (Bot, Recording) {
            let (mut bot, got) = recorded_by(rlv_on(), &["im:avatar", "im:object"]);
            bot.grid_mut().sightings = sightings;
            got.ask_objects(reaches, &[]);
            pass(&mut bot, Instant::now());
            asked(&mut bot);
            commands::take_log();
            (bot, got)
        }

        /// The handler has the bot make `lookup` at `now`, and asks what
        /// has come of it from then on.
        fn look_up(bot: &mut Bot, got: &Recording, lookup: Lookup, now: Instant) {
            got.look_up(lookup);
            got.ask_lookups(&[lookup]);
            pass(bot, now);
        }

        fn list(reach: Reach) -> Lookup {
            Lookup::Objects(reach)
        }

        /// The names of the objects the handler was given within its
        /// first reach.
        fn names(got: &Recording) -> Option<Vec<String>> {
            let objects = got.seen().objects[0].clone()?;
            Some(objects.into_iter().map(|object| object.name).collect())
        }

        fn listed() -> Option<events::Outcome> {
            Some(Ok(Found::Listed))
        }

        fn in_world(distance: f32) -> Described {
            Described {
                placement: Placed::InWorld,
                distance,
            }
        }

        // ------------------------------------------------- when known

        #[test]
        fn before_anything_looked_the_list_up() {
            // Scenario "Before anything looked the list up" of "When the
            // objects nearby are known": the scan runs, as with
            // `scan_distance`, and the simulator has named a bench.
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench"))], &[Reach::REGION]);
            bot.grid_mut().reach = 64.0;
            pass(&mut bot, Instant::now());
            assert_eq!(got.seen().objects, [None]);
            assert_eq!(asked(&mut bot), [], "reading the list asks nothing");
        }

        #[test]
        fn the_objects_nearby_looked_up_for_a_handler() {
            // Scenario "The objects nearby looked up for a handler" of
            // "Looking a value up", "The first lookup in a region" of "The
            // lookup of the objects nearby", and "A handler's lookup starts
            // the scan" of "Object scan".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 5.0, None)], &[Reach::REGION]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            assert_eq!(got.seen().looked_up, [None], "still asking");
            assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Properties(vec![1])]);
            assert_eq!(bot.next_deadline(), Some(now + commands::SCAN_POLL));
            // The simulator names the bench; the surroundings have not
            // settled.
            bot.grid_mut().sightings = vec![seen(1, 5.0, Some("Bench"))];
            pass(&mut bot, now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [None]);
            assert_eq!(got.seen().objects, [None]);
            got.nexts();
            pass(&mut bot, now + session::SCAN_QUIET);
            assert!(got.nexts() > 0, "the handler is asked for its next step");
            assert_eq!(got.seen().looked_up, [listed()]);
            let bench = events::Object {
                uuid: Some(prim(1)),
                name: "Bench".to_string(),
                owner: Some(Owner::Avatar(events::Avatar::new(jane_id(), "", None))),
                claimed_owner: None,
                described: Some(in_world(5.0)),
            };
            assert_eq!(got.seen().objects, [Some(vec![bench])]);
            assert_eq!(asked(&mut bot), [], "the properties were asked once");
            assert_eq!(bot.objects.poll, None);
        }

        #[test]
        fn after_a_lookup_the_list_is_known_for_the_stay() {
            // Scenarios "After a lookup" and "An object rezzed since" of
            // "When the objects nearby are known", and "A second lookup".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench"))], &[Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            assert_eq!(got.seen().looked_up, [listed()], "settled and named: at once");
            asked(&mut bot);
            // A box is rezzed: the list holds it, without a name.
            bot.grid_mut().sightings.push(seen(2, 5.0, None));
            pass(&mut bot, now + Duration::from_secs(60));
            assert_eq!(names(&got), Some(vec!["Bench".to_string(), String::new()]));
            assert_eq!(asked(&mut bot), [], "nothing is asked of the box for it");
            // A lookup a minute later is answered at once, the box named.
            bot.grid_mut().sightings[1] = seen(2, 5.0, Some("Box"));
            look_up(&mut bot, &got, list(Reach::REGION), now + Duration::from_secs(60));
            assert_eq!(got.seen().looked_up, [listed()]);
            assert_eq!(asked(&mut bot), [Call::Reach(None)], "no properties are asked");
        }

        #[test]
        fn a_simulator_that_does_not_finish() {
            // Scenario "A simulator that does not finish".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench")), seen(2, 5.0, None)], &[Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            pass(&mut bot, now + commands::SCAN_LIMIT - Duration::from_millis(1));
            assert_eq!(got.seen().looked_up, [None]);
            assert_eq!(commands::take_log(), Vec::<String>::new());
            pass(&mut bot, now + commands::SCAN_LIMIT);
            assert_eq!(got.seen().looked_up, [listed()], "answered, not failed");
            assert_eq!(names(&got), Some(vec!["Bench".to_string(), String::new()]));
            assert_eq!(
                commands::take_log(),
                [
                    "handlers: the objects nearby within 32 m listed with what is known: the simulator did not finish in \
                  30 s: 1 without properties"
                ]
            );
        }

        #[test]
        fn the_owners_names_are_not_waited_for() {
            // Scenario "Not for the owners' names".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench"))], &[Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            assert_eq!(got.seen().looked_up, [listed()]);
            assert_eq!(name_lookups(&mut bot), Vec::<Uuid>::new());
            let objects = got.seen().objects[0].clone().unwrap();
            assert_eq!(objects[0].owner, Some(Owner::Avatar(events::Avatar::new(jane_id(), "", None))));
        }

        // ---------------------------------------------------- failures

        #[test]
        fn teleported_away_while_waiting() {
            // Scenario "Teleported away while waiting", and "The next
            // region" as far as the bot goes.
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, None)], &[Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
            pass(&mut bot, now);
            assert_eq!(got.seen().looked_up, [Some(Err("the avatar left the region".to_string()))]);
            assert_eq!(bot.objects.poll, None, "nothing is looked at any more");
            // In the next region the list is looked up anew, and holds that
            // region's objects only.
            hear(&mut bot, SessionEvent::RegionEntered("Other".to_string()));
            bot.grid_mut().sightings = vec![seen(7, 2.0, Some("Bell"))];
            asked(&mut bot);
            look_up(&mut bot, &got, list(Reach::REGION), now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [listed()]);
            assert_eq!(names(&got), Some(vec!["Bell".to_string()]));
        }

        #[test]
        fn what_was_found_holds_for_one_stay() {
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench"))], &[Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            assert_eq!(names(&got), Some(vec!["Bench".to_string()]));
            hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
            hear(&mut bot, SessionEvent::RegionEntered("Other".to_string()));
            pass(&mut bot, now);
            assert_eq!(got.seen().objects, [None], "not known in the next region");
            assert_eq!(got.seen().looked_up, [None], "what was found is forgotten");
        }

        #[test]
        fn a_teleport_under_way_hides_the_list() {
            // Scenario "On the way to another region", as far as the bot
            // goes.
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench"))], &[Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            let _answer = send(&mut bot, "tp\t128\t128\t25\tHome");
            pass(&mut bot, now);
            assert_eq!(got.seen().objects, [None]);
        }

        #[test]
        fn without_a_session_the_lookup_fails_at_once() {
            // Scenario "No session".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench"))], &[Reach::REGION]);
            bot.grid_mut().offline = true;
            look_up(&mut bot, &got, list(Reach::REGION), now);
            assert_eq!(got.seen().looked_up, [Some(Err("there is no session".to_string()))]);
            assert_eq!(asked(&mut bot), []);
        }

        #[test]
        fn a_lookup_under_way_fails_when_the_session_is_lost() {
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, None)], &[Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            bot.drop_session();
            pass(&mut bot, now);
            assert_eq!(got.seen().looked_up, [Some(Err("the session was lost".to_string()))]);
        }

        // ------------------------------------------- within a distance

        #[test]
        fn further_than_the_object_scan_reaches() {
            // Scenarios "Further than the object scan reaches" and "The
            // same distance again" of "The objects within a distance".
            let now = Instant::now();
            let sign = seen(2, 80.0, Some("Sign"));
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench")), sign], &[Reach::metres(96), Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::metres(96)), now);
            assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Reach(Some(96.0))], "raised once");
            assert_eq!(got.seen().looked_up, [listed()]);
            let counts: Vec<Option<usize>> = got.seen().objects.iter().map(|objects| objects.as_ref().map(Vec::len)).collect();
            assert_eq!(counts, [Some(2), Some(2)], "the list holds the sign until the avatar leaves");
            // Read for another event, it is answered at once.
            look_up(&mut bot, &got, list(Reach::metres(96)), now + Duration::from_secs(60));
            assert_eq!(got.seen().looked_up, [listed()]);
            assert_eq!(asked(&mut bot), [Call::Reach(None)]);
        }

        #[test]
        fn a_list_is_known_as_far_as_a_lookup_listed() {
            // Scenario "Further than the object scan reaches" of "The
            // objects within a distance", after the list was looked up: the
            // list within 96 metres is not known from the region's, and its
            // own lookup raises the scan; a nearer one is.
            let now = Instant::now();
            let reaches = [Reach::REGION, Reach::metres(10), Reach::metres(96)];
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench")), seen(2, 80.0, Some("Sign"))], &reaches);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            let counts = |got: &Recording| -> Vec<Option<usize>> {
                got.seen().objects.iter().map(|objects| objects.as_ref().map(Vec::len)).collect()
            };
            assert_eq!(counts(&got), [Some(1), Some(1), None]);
            asked(&mut bot);
            look_up(&mut bot, &got, list(Reach::metres(96)), now);
            assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Reach(Some(96.0))]);
            assert_eq!(counts(&got), [Some(2), Some(1), Some(2)]);
        }

        #[test]
        fn shorter_than_the_object_scan_reaches() {
            // Scenario "Shorter than the object scan reaches", and "A
            // handler's list" of "What a scan asks for": properties are
            // asked for the root prims within the distance and what the
            // bot's own avatar wears, and for no other.
            let now = Instant::now();
            let hud = worn(3, own(), 0.0, "Hud");
            let hat = scan::Sighting {
                properties: None,
                ..worn(4, jane_id(), 2.0, "Hat")
            };
            let cushion = scan::Sighting {
                child: true,
                parent: Some(prim(1)),
                ..seen(5, 4.0, None)
            };
            let hud = scan::Sighting { properties: None, ..hud };
            let sightings = vec![seen(1, 5.0, None), seen(2, 30.0, None), hud, hat, cushion];
            let (mut bot, got) = around(sightings, &[Reach::metres(10)]);
            bot.grid_mut().reach = 256.0;
            look_up(&mut bot, &got, list(Reach::metres(10)), now);
            assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Properties(vec![1, 3])]);
            assert_eq!(bot.grid_mut().reach, 256.0, "the object scan reaches as far as before");
        }

        #[test]
        fn a_reach_that_is_no_distance_fails_at_once() {
            // Scenario "No distance".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench"))], &[Reach::NONE]);
            look_up(&mut bot, &got, list(Reach::NONE), now);
            assert_eq!(got.seen().looked_up, [Some(Err(events::NO_REACH.to_string()))]);
            assert_eq!(asked(&mut bot), [], "nothing is asked of the simulator");
            assert_eq!(got.seen().objects, [None]);
        }

        // ------------------------------------------ one object by UUID

        fn thing(placement: Told, distance: f32) -> Thing {
            Thing {
                placement,
                prims: Vec::new(),
                distance: Some(distance),
            }
        }

        fn object(n: u8) -> Lookup {
            Lookup::Object(prim(n))
        }

        fn described(placement: Placed, distance: f32) -> Option<events::Outcome> {
            Some(Ok(Found::Described(Described { placement, distance })))
        }

        #[test]
        fn an_object_described_already_is_told_at_once() {
            // Scenario "Described already" of "The lookup of an object",
            // and "An object looked up by its UUID for a handler".
            let now = Instant::now();
            let (mut bot, got) = around(Vec::new(), &[]);
            bot.grid_mut().things = vec![(prim(1), thing(Told::InWorld, 5.0))];
            look_up(&mut bot, &got, object(1), now);
            assert_eq!(got.seen().looked_up, [described(Placed::InWorld, 5.0)]);
            assert_eq!(asked(&mut bot), [], "nothing is asked of the simulator");
        }

        #[test]
        fn the_first_read_of_an_object_in_a_region() {
            // Scenarios "The first read in a region" and "No properties
            // asked".
            let now = Instant::now();
            let (mut bot, got) = around(Vec::new(), &[]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            look_up(&mut bot, &got, object(1), now);
            assert_eq!(got.seen().looked_up, [None]);
            assert_eq!(asked(&mut bot), [Call::Reach(None)], "the scan is started");
            bot.grid_mut().things = vec![(prim(1), thing(Told::InWorld, 5.0))];
            pass(&mut bot, now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [described(Placed::InWorld, 5.0)]);
            assert_eq!(asked(&mut bot), [], "no properties are asked");
        }

        #[test]
        fn an_object_that_is_not_around() {
            // Scenario "An object that is not around" of "The lookup of an
            // object" and of "Looking a value up", and "Asked again for a
            // later event".
            let now = Instant::now();
            let (mut bot, got) = around(Vec::new(), &[]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            look_up(&mut bot, &got, object(1), now);
            pass(&mut bot, now + session::SCAN_QUIET - Duration::from_millis(1));
            assert_eq!(got.seen().looked_up, [None]);
            got.nexts();
            // At the next look, every `SCAN_POLL`.
            pass(&mut bot, now + session::SCAN_QUIET - Duration::from_millis(1) + commands::SCAN_POLL);
            assert!(got.nexts() > 0);
            assert_eq!(got.seen().looked_up, [Some(Err(NOT_AROUND.to_string()))]);
            // The object comes within reach before the next message.
            bot.grid_mut().things = vec![(prim(1), thing(Told::InWorld, 8.0))];
            look_up(&mut bot, &got, object(1), now + Duration::from_secs(10));
            assert_eq!(got.seen().looked_up, [described(Placed::InWorld, 8.0)]);
        }

        #[test]
        fn a_region_that_does_not_settle() {
            // Scenario "A region that does not settle".
            let now = Instant::now();
            let (mut bot, got) = around(Vec::new(), &[]);
            bot.grid_mut().settled_at = Some(now + Duration::from_secs(60));
            look_up(&mut bot, &got, object(1), now);
            pass(&mut bot, now + msglog::NAME_WAIT - Duration::from_millis(1));
            assert_eq!(got.seen().looked_up, [None]);
            pass(&mut bot, now + msglog::NAME_WAIT);
            assert_eq!(got.seen().looked_up, [Some(Err(lookups::too_late(msglog::NAME_WAIT)))]);
        }

        #[test]
        fn where_each_object_is() {
            // Scenarios of "Placement and distance of an object", as far as
            // the bot gives them: in the world, a HUD and something worn,
            // worn by another, and a child prim at its root's distance.
            let now = Instant::now();
            let (mut bot, got) = around(Vec::new(), &[]);
            bot.grid_mut().things = vec![
                (prim(1), thing(Told::InWorld, 3.24)),
                (prim(2), thing(Told::Hud, 0.0)),
                (prim(3), thing(Told::Worn, 0.0)),
                (prim(4), thing(Told::WornBy(jane_id()), 4.0)),
                (prim(5), thing(Told::InWorld, 2.5)),
            ];
            let lookups: Vec<Lookup> = (1..=5).map(object).collect();
            for lookup in &lookups {
                got.look_up(*lookup);
            }
            got.ask_lookups(&lookups);
            pass(&mut bot, now);
            assert_eq!(
                got.seen().looked_up,
                [
                    described(Placed::InWorld, 3.24),
                    described(Placed::Hud, 0.0),
                    described(Placed::Worn, 0.0),
                    described(Placed::WornBy, 4.0),
                    described(Placed::InWorld, 2.5),
                ]
            );
            assert_eq!(asked(&mut bot), []);
        }

        // ------------------------------------------------- the elements

        /// `around`, with the list looked up.
        fn listed_around(sightings: Vec<scan::Sighting>, reaches: &[Reach]) -> (Bot, Recording) {
            let (mut bot, got) = around(sightings, reaches);
            look_up(&mut bot, &got, list(Reach::REGION), Instant::now());
            assert_eq!(got.seen().looked_up, [listed()]);
            asked(&mut bot);
            (bot, got)
        }

        #[test]
        fn the_objects_around_the_avatar() {
            // Scenarios "Objects around the avatar" and "Further than the
            // object scan reaches" of "The objects nearby".
            let sightings = vec![
                seen(2, 10.0, Some("Lamp")),
                seen(1, 3.0, Some("Bench")),
                seen(3, 40.0, Some("Sign")),
            ];
            let (_, got) = listed_around(sightings, &[Reach::REGION]);
            assert_eq!(names(&got), Some(vec!["Bench".to_string(), "Lamp".to_string()]));
        }

        #[test]
        fn what_the_avatar_wears_and_what_others_wear() {
            // Scenarios "What the bot's avatar wears" and "What another
            // avatar wears, and parts".
            let chair = seen(1, 2.0, Some("Chair"));
            let cushion = scan::Sighting {
                child: true,
                parent: Some(prim(1)),
                ..seen(2, 2.0, Some("Cushion"))
            };
            let sightings = vec![
                chair,
                cushion,
                worn(3, own(), 0.0, "Radio"),
                worn(4, own(), 0.0, "Hud"),
                worn(5, jane_id(), 1.0, "Hat"),
            ];
            let (mut bot, got) = around(sightings, &[Reach::REGION]);
            bot.grid_mut().things = vec![(prim(4), thing(Told::Hud, 0.0)), (prim(3), thing(Told::Worn, 0.0))];
            look_up(&mut bot, &got, list(Reach::REGION), Instant::now());
            let objects = got.seen().objects[0].clone().unwrap();
            let seen: Vec<(String, Option<Described>)> = objects.into_iter().map(|object| (object.name, object.described)).collect();
            let at = |placement| Some(Described { placement, distance: 0.0 });
            assert_eq!(
                seen,
                [
                    ("Radio".to_string(), at(Placed::Worn)),
                    ("Hud".to_string(), at(Placed::Hud)),
                    ("Chair".to_string(), Some(in_world(2.0))),
                ]
            );
        }

        #[test]
        fn the_nearest_first_and_after_the_avatar_moved() {
            // Scenarios "The nearest of two" and "After the avatar moved"
            // of "The elements of the objects nearby", and "Two objects of
            // one name" of "The order of a kept list": the further has the
            // lower UUID.
            let (mut bot, got) = listed_around(
                vec![seen(1, 12.0, Some("Radio box")), seen(2, 4.0, Some("Radio box"))],
                &[Reach::REGION],
            );
            let uuids = |got: &Recording| -> Vec<Option<Uuid>> {
                got.seen().objects[0].clone().unwrap().iter().map(|object| object.uuid).collect()
            };
            assert_eq!(uuids(&got), [Some(prim(2)), Some(prim(1))]);
            bot.grid_mut().sightings = vec![seen(1, 3.0, Some("Radio box")), seen(2, 9.0, Some("Radio box"))];
            pass(&mut bot, Instant::now());
            assert_eq!(uuids(&got), [Some(prim(1)), Some(prim(2))]);
            let distance = got.seen().objects[0].clone().unwrap()[0]
                .described
                .map(|described| described.distance);
            assert_eq!(distance, Some(3.0));
            // Two equally far are in the order of their UUIDs.
            bot.grid_mut().sightings = vec![seen(2, 5.0, Some("Radio box")), seen(1, 5.0, Some("Radio box"))];
            pass(&mut bot, Instant::now());
            assert_eq!(uuids(&got), [Some(prim(1)), Some(prim(2))]);
        }

        #[test]
        fn the_owner_of_an_element() {
            // Scenarios "The owner" and "A group's object".
            let sign = scan::Sighting {
                properties: Some(Properties {
                    object: prim(2),
                    owner: Uuid::nil(),
                    group: club(),
                    name: "Sign".to_string(),
                    description: String::new(),
                }),
                ..seen(2, 6.0, None)
            };
            let (_, got) = listed_around(vec![seen(1, 3.0, Some("Bench")), sign], &[Reach::REGION]);
            let owners: Vec<Option<Owner>> = got.seen().objects[0]
                .clone()
                .unwrap()
                .into_iter()
                .map(|object| object.owner)
                .collect();
            assert_eq!(
                owners,
                [
                    Some(Owner::Avatar(events::Avatar::new(jane_id(), "", None))),
                    Some(Owner::Group(events::Group::new(club(), ""))),
                ]
            );
        }

        // ---------------------------------------------------------- RLV

        #[test]
        fn a_list_cut_to_what_the_avatar_sees() {
            // Scenarios "A list cut to what the avatar sees" and "An object
            // beyond the limit" of "The objects nearby as a list".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 5.0, Some("Bench")), seen(2, 20.0, Some("Lamp"))], &[Reach::metres(64)]);
            says(&mut bot, &collar(), "@camdrawmax:10=n");
            pass(&mut bot, now);
            asked(&mut bot);
            look_up(&mut bot, &got, list(Reach::metres(64)), now);
            assert_eq!(asked(&mut bot), [Call::Reach(None)], "no further for it");
            assert_eq!(names(&got), Some(vec!["Bench".to_string()]));
            // The lamp is described, beyond the limit.
            bot.grid_mut().things = vec![(prim(2), thing(Told::InWorld, 20.0)), (prim(1), thing(Told::InWorld, 5.0))];
            look_up(&mut bot, &got, object(2), now);
            assert_eq!(got.seen().looked_up, [Some(Err(NOT_AROUND.to_string()))]);
            look_up(&mut bot, &got, object(1), now);
            assert_eq!(got.seen().looked_up, [described(Placed::InWorld, 5.0)]);
        }

        #[test]
        fn a_hidden_owner_and_those_never_hidden() {
            // Scenarios "A hidden owner", "The bot's own and a group's" and
            // "RLV off".
            let sign = scan::Sighting {
                properties: Some(Properties {
                    object: prim(2),
                    owner: club(),
                    group: club(),
                    name: "Sign".to_string(),
                    description: String::new(),
                }),
                ..seen(2, 6.0, None)
            };
            let sightings = vec![owned(1, 3.0, Some("Bench"), john_id()), sign, worn(3, own(), 0.0, "Radio")];
            let (mut bot, got) = listed_around(sightings, &[Reach::REGION]);
            says(&mut bot, &collar(), "@shownames=n");
            pass(&mut bot, Instant::now());
            let objects = got.seen().objects[0].clone().unwrap();
            let owners: Vec<(String, Option<Uuid>)> = objects
                .iter()
                .map(|object| {
                    let owner = object.owner.as_ref().map(|owner| match owner {
                        Owner::Avatar(avatar) => avatar.uuid,
                        Owner::Group(group) => group.uuid,
                    });
                    (object.name.clone(), owner)
                })
                .collect();
            assert_eq!(
                owners,
                [
                    ("Radio".to_string(), Some(own())),
                    ("Bench".to_string(), None),
                    ("Sign".to_string(), Some(club())),
                ]
            );
            assert_eq!(objects[1].described, Some(in_world(3.0)), "the rest as without");
            ok(&mut bot, "rlv\tmode\toff");
            pass(&mut bot, Instant::now());
            let objects = got.seen().objects[0].clone().unwrap();
            assert!(matches!(&objects[1].owner, Some(Owner::Avatar(avatar)) if avatar.uuid == john_id()));
        }

        #[test]
        fn a_handler_that_reads_nothing_of_objects_sends_nothing() {
            // Scenario "A handler that reads nothing of objects" of "Object
            // scan": reading the list as it is asks nothing.
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench"))], &[Reach::REGION, Reach::metres(96)]);
            got.ask_objects(&[Reach::REGION], &[prim(1)]);
            pass(&mut bot, Instant::now());
            assert_eq!(got.seen().near_objects, [None]);
            assert_eq!(asked(&mut bot), []);
            look_up(&mut bot, &got, list(Reach::REGION), Instant::now());
            assert_eq!(got.seen().near_objects, [Some(true)]);
        }

        // --------------------------------- an object nearby, looked up

        fn named(name: &str, reach: Reach) -> Lookup {
            Lookup::ObjectNamed(events::ObjectName::of(name), reach)
        }

        fn of(n: u8, reach: Reach) -> Lookup {
            Lookup::ObjectOf(prim(n), reach)
        }

        fn here() -> Option<events::Outcome> {
            Some(Ok(Found::Here))
        }

        /// The UUIDs of the objects the handler was given by a name.
        fn found_named(got: &Recording) -> Vec<Option<Uuid>> {
            got.seen()
                .objects_named
                .iter()
                .map(|object| object.as_ref().and_then(|object| object.uuid))
                .collect()
        }

        /// Jane Doe's `name`, this far away, as the `View` gives it.
        fn jane_object(n: u8, name: &str, described: Described) -> events::Object {
            events::Object {
                uuid: Some(prim(n)),
                name: name.to_string(),
                owner: Some(Owner::Avatar(events::Avatar::new(jane_id(), "", None))),
                claimed_owner: None,
                described: Some(described),
            }
        }

        /// A child prim of prim `root`, named, where its root is.
        fn part(n: u8, root: u8, distance: f32, name: &str) -> scan::Sighting {
            scan::Sighting {
                child: true,
                parent: Some(prim(root)),
                ..seen(n, distance, Some(name))
            }
        }

        #[test]
        fn the_object_of_a_name_as_the_bot_has_it() {
            // Scenarios "By its name", "Whatever the case", "The whole
            // name", "The nearest of two", "Something the avatar wears",
            // "What another avatar wears, by its name" and "Beyond the
            // distance" of "The lookup of an object nearby", as far as the
            // bot has the objects: the list was never looked up.
            let sightings = vec![
                seen(1, 4.0, Some("Radio box")),
                seen(2, 12.0, Some("Radio box")),
                worn(3, own(), 0.0, "Remote"),
                worn(4, jane_id(), 1.0, "Collar"),
                seen(5, 20.0, Some("Lamp")),
            ];
            let (mut bot, got) = around(sightings, &[Reach::REGION]);
            bot.grid_mut().things = vec![(prim(3), thing(Told::Hud, 0.0)), (prim(4), thing(Told::WornBy(jane_id()), 1.0))];
            got.ask_objects_found(
                &[
                    ("Radio box", Reach::REGION),
                    ("radio box", Reach::REGION),
                    (" RADIO BOX ", Reach::REGION),
                    ("Radio", Reach::REGION),
                    ("remote", Reach::REGION),
                    ("Collar", Reach::REGION),
                    ("Lamp", Reach::metres(10)),
                    ("Lamp", Reach::metres(20)),
                ],
                &[],
            );
            pass(&mut bot, Instant::now());
            assert_eq!(got.seen().objects_named[0], Some(jane_object(1, "Radio box", in_world(4.0))));
            assert_eq!(
                found_named(&got),
                [
                    Some(prim(1)),
                    Some(prim(1)),
                    Some(prim(1)),
                    None,
                    Some(prim(3)),
                    None,
                    None,
                    Some(prim(5))
                ]
            );
            let remote = got.seen().objects_named[4].clone().unwrap();
            let hud = Described {
                placement: Placed::Hud,
                distance: 0.0,
            };
            assert_eq!((remote.name.as_str(), remote.described), ("Remote", Some(hud)));
            // Neither the list nor the simulator was asked for it.
            assert_eq!(got.seen().objects, [None]);
            assert_eq!(asked(&mut bot), []);
        }

        #[test]
        fn the_object_of_a_uuid_as_the_bot_has_it() {
            // Scenarios "A child prim, by its UUID", "What another avatar
            // wears, by its UUID" and "Beyond the distance", as far as the
            // bot has the objects: the list was never looked up.
            let sightings = vec![
                seen(1, 3.0, Some("Door")),
                part(2, 1, 3.0, "Open"),
                worn(3, jane_id(), 1.0, "Collar"),
                seen(4, 20.0, Some("Lamp")),
                seen(5, 5.0, None),
            ];
            let (mut bot, got) = around(sightings, &[Reach::REGION]);
            bot.grid_mut().things = vec![(prim(3), thing(Told::WornBy(jane_id()), 1.0))];
            got.ask_objects_found(
                &[],
                &[
                    (prim(2), Reach::REGION),
                    (prim(3), Reach::REGION),
                    (prim(4), Reach::metres(10)),
                    (prim(4), Reach::REGION),
                    (prim(5), Reach::REGION),
                    (prim(9), Reach::REGION),
                ],
            );
            pass(&mut bot, Instant::now());
            let found = got.seen().objects_of;
            assert_eq!(found[0], Some(jane_object(2, "Open", in_world(3.0))), "where its root prim is");
            let collar = found[1].clone().unwrap();
            let worn_by = Described {
                placement: Placed::WornBy,
                distance: 1.0,
            };
            assert_eq!((collar.name.as_str(), collar.described), ("Collar", Some(worn_by)));
            assert_eq!(found[2], None, "beyond the distance");
            assert_eq!(found[3].as_ref().map(|lamp| lamp.name.as_str()), Some("Lamp"));
            assert_eq!(found[4], None, "without its properties");
            assert_eq!(found[5], None, "not described");
            assert_eq!(got.seen().objects, [None]);
            assert_eq!(asked(&mut bot), []);
        }

        #[test]
        fn the_first_lookup_by_a_name_in_a_region() {
            // Scenarios "The first lookup in a region" of "How an object
            // nearby is looked up", "An object nearby looked up by its name
            // for a handler" of "Looking a value up", and "A lookup of one
            // object starts the scan" of "Object scan".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 4.0, None), seen(2, 8.0, None)], &[Reach::REGION]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            got.ask_objects_found(&[("radio box", Reach::REGION)], &[]);
            look_up(&mut bot, &got, named("radio box", Reach::REGION), now);
            assert_eq!(got.seen().looked_up, [None], "still asking");
            assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Properties(vec![1, 2])]);
            // The simulator names the box, and not the other; the
            // surroundings have not settled.
            bot.grid_mut().sightings[0] = seen(1, 4.0, Some("Radio box"));
            got.nexts();
            pass(&mut bot, now + Duration::from_secs(1));
            assert!(got.nexts() > 0, "the handler is asked for its next step");
            assert_eq!(got.seen().looked_up, [here()]);
            assert_eq!(got.seen().objects_named, [Some(jane_object(1, "Radio box", in_world(4.0)))]);
            assert_eq!(bot.objects.poll, None, "nothing is looked at any more");
        }

        #[test]
        fn an_object_known_already_is_found_at_once() {
            // Scenario "Known already" of "How an object nearby is looked
            // up": nothing is asked of the simulator.
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 4.0, Some("Radio box"))], &[Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            asked(&mut bot);
            look_up(&mut bot, &got, named("Radio box", Reach::REGION), now + Duration::from_secs(60));
            assert_eq!(got.seen().looked_up, [here()]);
            assert_eq!(asked(&mut bot), []);
            look_up(&mut bot, &got, of(1, Reach::REGION), now + Duration::from_secs(60));
            assert_eq!(got.seen().looked_up, [here()]);
            assert_eq!(asked(&mut bot), []);
        }

        #[test]
        fn before_the_list_is_complete_the_nearest_named() {
            // Scenario "Before the list is complete": the further box is
            // named first.
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 4.0, None), seen(2, 12.0, None)], &[Reach::REGION]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            got.ask_objects_found(&[("Radio box", Reach::REGION)], &[]);
            look_up(&mut bot, &got, named("Radio box", Reach::REGION), now);
            bot.grid_mut().sightings[1] = seen(2, 12.0, Some("Radio box"));
            pass(&mut bot, now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [here()]);
            assert_eq!(found_named(&got), [Some(prim(2))]);
            // Once the other is named, the nearest is read.
            bot.grid_mut().sightings[0] = seen(1, 4.0, Some("Radio box"));
            pass(&mut bot, now + Duration::from_secs(2));
            assert_eq!(found_named(&got), [Some(prim(1))]);
        }

        #[test]
        fn a_uuid_the_simulator_has_described() {
            // Scenarios "A UUID the simulator has described" of "How an
            // object nearby is looked up", "An object nearby looked up by
            // its UUID for a handler" of "Looking a value up", and "One
            // object by its UUID" of "What a scan asks for".
            let now = Instant::now();
            let sightings: Vec<scan::Sighting> = (1..=90).map(|n| seen(n, f32::from(n), None)).collect();
            let (mut bot, got) = around(sightings, &[Reach::REGION]);
            bot.grid_mut().reach = 256.0;
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            got.ask_objects_found(&[], &[(prim(7), Reach::REGION)]);
            look_up(&mut bot, &got, of(7, Reach::REGION), now);
            assert_eq!(got.seen().looked_up, [None]);
            assert_eq!(
                asked(&mut bot),
                [Call::Reach(None), Call::Properties(vec![7])],
                "of that prim alone"
            );
            bot.grid_mut().sightings[6] = part(7, 1, 7.0, "Bench");
            pass(&mut bot, now + Duration::from_millis(500));
            assert_eq!(got.seen().looked_up, [here()]);
            assert_eq!(got.seen().objects_of, [Some(jane_object(7, "Bench", in_world(7.0)))]);
            assert_eq!(asked(&mut bot), [], "of no other prim");
        }

        #[test]
        fn a_child_prim_looked_up_by_its_uuid_for_a_handler() {
            // Scenario "An object nearby looked up by its UUID for a
            // handler" of "Looking a value up": described and named, it is
            // told without a wait.
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Door")), part(2, 1, 3.0, "Open")], &[Reach::REGION]);
            got.ask_objects_found(&[], &[(prim(2), Reach::REGION)]);
            look_up(&mut bot, &got, of(2, Reach::REGION), now);
            assert_eq!(got.seen().looked_up, [here()]);
            assert_eq!(got.seen().objects_of, [Some(jane_object(2, "Open", in_world(3.0)))]);
            assert_eq!(asked(&mut bot), []);
        }

        #[test]
        fn a_uuid_not_described_yet() {
            // Scenario "A UUID not described yet".
            let now = Instant::now();
            let (mut bot, got) = around(Vec::new(), &[Reach::REGION]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            look_up(&mut bot, &got, of(3, Reach::REGION), now);
            assert_eq!(asked(&mut bot), [Call::Reach(None)], "the scan is started");
            bot.grid_mut().sightings = vec![seen(3, 5.0, None)];
            pass(&mut bot, now + Duration::from_secs(1));
            assert_eq!(asked(&mut bot), [Call::Properties(vec![3])]);
            assert_eq!(got.seen().looked_up, [None]);
            bot.grid_mut().sightings = vec![seen(3, 5.0, Some("Box"))];
            pass(&mut bot, now + Duration::from_secs(2));
            assert_eq!(got.seen().looked_up, [here()]);
        }

        #[test]
        fn one_lookup_for_two() {
            // Scenario "One lookup for two".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 4.0, None)], &[Reach::REGION]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            got.look_up(named("radio box", Reach::REGION));
            look_up(&mut bot, &got, named(" Radio Box", Reach::REGION), now);
            assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Properties(vec![1])]);
            bot.grid_mut().sightings = vec![seen(1, 4.0, Some("Radio box"))];
            pass(&mut bot, now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [here()]);
        }

        #[test]
        fn within_a_distance_and_beyond_it() {
            // Scenarios "Within a distance" and "Beyond the distance" of
            // "The lookup of an object nearby".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(2, 20.0, Some("Lamp"))], &[Reach::REGION]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            look_up(&mut bot, &got, named("Sign", Reach::metres(96)), now);
            assert_eq!(got.seen().looked_up, [None]);
            assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Reach(Some(96.0))]);
            // The simulator describes the sign, and names it.
            bot.grid_mut().sightings.push(seen(1, 80.0, None));
            pass(&mut bot, now + Duration::from_secs(1));
            assert_eq!(asked(&mut bot), [Call::Properties(vec![1])]);
            bot.grid_mut().sightings[1] = seen(1, 80.0, Some("Sign"));
            pass(&mut bot, now + Duration::from_secs(2));
            assert_eq!(got.seen().looked_up, [here()]);
            // Once the surroundings have settled, the lamp is not found
            // within 10 metres.
            let later = now + session::SCAN_QUIET;
            look_up(&mut bot, &got, named("Lamp", Reach::metres(10)), later);
            let no_lamp = "no object within 10 m is named `lamp`".to_string();
            assert_eq!(got.seen().looked_up, [Some(Err(no_lamp))]);
            look_up(&mut bot, &got, of(2, Reach::metres(10)), later);
            let not_described = format!("the simulator has described no object {} within 10 m", prim(2));
            assert_eq!(got.seen().looked_up, [Some(Err(not_described))]);
        }

        #[test]
        fn no_object_of_the_name() {
            // Scenarios "No object of the name" of "A lookup of an object
            // nearby that fails" and of "Looking a value up", and "What
            // another avatar wears, by its name".
            let now = Instant::now();
            let sightings = vec![
                seen(1, 4.0, Some("Radio box")),
                seen(2, 8.0, None),
                worn(3, jane_id(), 1.0, "Collar"),
            ];
            let (mut bot, got) = around(sightings, &[Reach::REGION]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            look_up(&mut bot, &got, named("No such thing", Reach::REGION), now);
            got.look_up(named("Collar", Reach::REGION));
            pass(&mut bot, now);
            pass(&mut bot, now + session::SCAN_QUIET);
            assert_eq!(got.seen().looked_up, [None], "one of the list is not named");
            bot.grid_mut().sightings[1] = seen(2, 8.0, Some("Chair"));
            got.nexts();
            pass(&mut bot, now + session::SCAN_QUIET + Duration::from_secs(1));
            assert!(got.nexts() > 0, "the handler is asked for its next step");
            let why = "no object within 32 m is named `no such thing`".to_string();
            assert_eq!(got.seen().looked_up, [Some(Err(why))]);
            got.ask_lookups(&[named("Collar", Reach::REGION)]);
            pass(&mut bot, now + session::SCAN_QUIET + Duration::from_secs(1));
            assert_eq!(
                got.seen().looked_up,
                [Some(Err("no object within 32 m is named `collar`".to_string()))]
            );
        }

        #[test]
        fn nothing_of_the_name_with_the_list_known() {
            // Scenario "Nothing of the name, with the list known".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 4.0, Some("Radio box"))], &[Reach::REGION]);
            look_up(&mut bot, &got, list(Reach::REGION), now);
            asked(&mut bot);
            look_up(&mut bot, &got, named("No such thing", Reach::REGION), now + Duration::from_secs(60));
            assert!(matches!(&got.seen().looked_up[..], [Some(Err(_))]), "{:?}", got.seen().looked_up);
            assert!(!asked(&mut bot).iter().any(|call| matches!(call, Call::Properties(_))));
        }

        #[test]
        fn a_uuid_that_is_not_around() {
            // Scenarios "A UUID that is not around" and "An object that is
            // not around" of "Looking a value up".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 4.0, Some("Radio box"))], &[Reach::REGION]);
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            look_up(&mut bot, &got, of(9, Reach::REGION), now);
            pass(&mut bot, now + session::SCAN_QUIET - Duration::from_millis(1));
            assert_eq!(got.seen().looked_up, [None]);
            pass(&mut bot, now + session::SCAN_QUIET + commands::SCAN_POLL);
            let why = format!("the simulator has described no object {} within 32 m", prim(9));
            assert_eq!(got.seen().looked_up, [Some(Err(why))]);
        }

        #[test]
        fn a_simulator_that_does_not_finish_fails_a_lookup_by_a_name() {
            // Scenario "A simulator that does not finish" of "A lookup of an
            // object nearby that fails".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, Some("Bench")), seen(2, 5.0, None)], &[Reach::REGION]);
            look_up(&mut bot, &got, named("Radio box", Reach::REGION), now);
            pass(&mut bot, now + commands::SCAN_LIMIT - Duration::from_millis(1));
            assert_eq!(got.seen().looked_up, [None]);
            pass(&mut bot, now + commands::SCAN_LIMIT);
            assert_eq!(got.seen().looked_up, [Some(Err(lookups::too_late(commands::SCAN_LIMIT)))]);
        }

        #[test]
        fn a_text_that_is_no_name_and_a_reach_that_is_none_fail_at_once() {
            // Scenario "A text that is no name", and a distance out of 1 to
            // 1024 metres.
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, None)], &[Reach::REGION]);
            for text in ["r".repeat(70), String::new()] {
                look_up(&mut bot, &got, named(&text, Reach::REGION), now);
                assert_eq!(got.seen().looked_up, [Some(Err(NO_OBJECT_NAME.to_string()))], "{text:?}");
            }
            look_up(&mut bot, &got, named("Bench", Reach::NONE), now);
            assert_eq!(got.seen().looked_up, [Some(Err(events::NO_REACH.to_string()))]);
            look_up(&mut bot, &got, of(1, Reach::NONE), now);
            assert_eq!(got.seen().looked_up, [Some(Err(events::NO_REACH.to_string()))]);
            assert_eq!(asked(&mut bot), []);
        }

        #[test]
        fn a_lookup_of_an_object_nearby_without_a_session_and_teleported_away() {
            // Scenarios "No session", "Teleported away while waiting" and
            // "The next region".
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 3.0, None)], &[Reach::REGION]);
            got.ask_objects_found(&[("Bell", Reach::REGION)], &[]);
            look_up(&mut bot, &got, named("Bell", Reach::REGION), now);
            hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
            pass(&mut bot, now);
            assert_eq!(got.seen().looked_up, [Some(Err("the avatar left the region".to_string()))]);
            assert_eq!(bot.objects.poll, None);
            hear(&mut bot, SessionEvent::RegionEntered("Other".to_string()));
            bot.grid_mut().sightings = vec![seen(7, 2.0, Some("Bell"))];
            look_up(&mut bot, &got, named("Bell", Reach::REGION), now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [here()]);
            assert_eq!(found_named(&got), [Some(prim(7))], "the bell of that region");
            bot.grid_mut().offline = true;
            look_up(&mut bot, &got, of(7, Reach::REGION), now + Duration::from_secs(2));
            assert_eq!(got.seen().looked_up, [Some(Err("there is no session".to_string()))]);
        }

        #[test]
        fn a_failed_lookup_is_asked_again_for_a_later_event() {
            // Scenario "Asked again for a later event".
            let now = Instant::now();
            let (mut bot, got) = around(Vec::new(), &[Reach::REGION]);
            look_up(&mut bot, &got, named("Radio box", Reach::REGION), now);
            assert!(matches!(&got.seen().looked_up[..], [Some(Err(_))]));
            bot.grid_mut().sightings = vec![seen(1, 4.0, None)];
            asked(&mut bot);
            bot.grid_mut().settled_at = Some(now + Duration::from_secs(5));
            look_up(&mut bot, &got, named("Radio box", Reach::REGION), now + Duration::from_secs(1));
            assert_eq!(got.seen().looked_up, [None]);
            assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Properties(vec![1])], "asked again");
            bot.grid_mut().sightings = vec![seen(1, 4.0, Some("Radio box"))];
            pass(&mut bot, now + Duration::from_secs(2));
            assert_eq!(got.seen().looked_up, [here()]);
        }

        #[test]
        fn a_lookup_by_a_name_asks_as_the_list_does() {
            // Scenario "One object by its name" of "What a scan asks for":
            // the root prims within the distance and what the avatar wears.
            let now = Instant::now();
            let sightings = vec![
                seen(1, 4.0, None),
                part(2, 1, 4.0, "Cushion"),
                scan::Sighting {
                    properties: None,
                    ..part(3, 1, 4.0, "")
                },
                worn(4, own(), 0.0, "Hud"),
                scan::Sighting {
                    properties: None,
                    ..worn(5, own(), 0.0, "")
                },
                seen(6, 40.0, None),
            ];
            let (mut bot, got) = around(sightings, &[Reach::REGION]);
            bot.grid_mut().reach = 256.0;
            bot.grid_mut().settled_at = Some(now + session::SCAN_QUIET);
            look_up(&mut bot, &got, named("Radio box", Reach::metres(10)), now);
            assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Properties(vec![1, 5])]);
        }

        #[test]
        fn a_lookup_leaves_the_list_as_it_was() {
            // A lookup that ran to its end does not make the list ready.
            let now = Instant::now();
            let (mut bot, got) = around(vec![seen(1, 4.0, Some("Bench"))], &[Reach::REGION]);
            look_up(&mut bot, &got, named("No such thing", Reach::REGION), now);
            assert!(matches!(&got.seen().looked_up[..], [Some(Err(_))]));
            look_up(&mut bot, &got, named("Bench", Reach::REGION), now);
            assert_eq!(got.seen().looked_up, [here()]);
            assert_eq!(got.seen().objects, [None], "the list was not looked up");
        }

        #[test]
        fn an_object_looked_up_beyond_the_limit_and_its_hidden_owner() {
            // Scenarios "An object looked up beyond the limit" and "The
            // hidden owner of an object looked up" of "The objects nearby as
            // a list".
            let now = Instant::now();
            let sightings = vec![owned(1, 5.0, Some("Bench"), john_id()), seen(2, 20.0, Some("Lamp"))];
            let (mut bot, got) = around(sightings, &[Reach::REGION]);
            says(&mut bot, &collar(), "@camdrawmax:10=n");
            pass(&mut bot, now);
            asked(&mut bot);
            look_up(&mut bot, &got, named("Lamp", Reach::metres(64)), now);
            assert_eq!(
                got.seen().looked_up,
                [Some(Err("no object within 10 m is named `lamp`".to_string()))]
            );
            look_up(&mut bot, &got, of(2, Reach::REGION), now);
            assert!(matches!(&got.seen().looked_up[..], [Some(Err(_))]));
            assert!(!asked(&mut bot).contains(&Call::Reach(Some(64.0))), "no further for it");
            says(&mut bot, &collar(), "@shownames=n");
            got.ask_objects_found(&[("Bench", Reach::REGION)], &[(prim(1), Reach::REGION)]);
            look_up(&mut bot, &got, named("Bench", Reach::REGION), now);
            assert_eq!(got.seen().looked_up, [here()]);
            let found = [got.seen().objects_named[0].clone(), got.seen().objects_of[0].clone()];
            for object in found {
                let object = object.expect("the bench");
                assert_eq!((object.name.as_str(), object.owner), ("Bench", None));
                assert_eq!(object.described, Some(in_world(5.0)));
            }
        }
    }
}

#[cfg(test)]
mod ding_tests {
    use super::testing::{ok, refused};
    use super::*;
    use crate::config::testing::{bare, rlv_on};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    /// The files the stand-in player was given, with the word it owes.
    type Given = Arc<Mutex<Vec<(PathBuf, ding::Done)>>>;

    struct Player(Given);

    impl ding::Player for Player {
        fn play(&mut self, path: PathBuf, done: ding::Done) {
            self.0.lock().unwrap().push((path, done));
        }
    }

    /// The web interface as far as dings go: the files it was told of.
    struct Pages(Arc<Mutex<Vec<String>>>);

    impl Module for Pages {
        fn interface(&self) -> Interface {
            Interface::Web
        }

        fn ding(&mut self, file: &str) {
            self.0.lock().unwrap().push(file.to_string());
        }

        fn event(&mut self, _event: Box<dyn std::any::Any + Send>, _view: &dyn View) -> Option<Asked> {
            None
        }

        fn as_any(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    /// A bot with a sounds directory holding `bell.ogg` and `camera-shutter.wav`,
    /// and with a player and pages as asked.
    struct Rig {
        bot: Bot,
        incoming: Receiver<Event>,
        given: Given,
        pages: Arc<Mutex<Vec<String>>>,
        dir: PathBuf,
    }

    impl Rig {
        fn new(name: &str, player: bool, web: bool) -> Rig {
            Rig::with(name, player, web, bare())
        }

        fn with(name: &str, player: bool, web: bool, config: Config) -> Rig {
            let dir = std::env::temp_dir().join(format!("rslbot-bot-ding-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("bell.ogg"), b"OggS").unwrap();
            std::fs::write(dir.join("camera-shutter.wav"), b"RIFF").unwrap();
            let pages = Arc::new(Mutex::new(Vec::new()));
            let modules: Vec<Box<dyn Module>> = match web {
                true => vec![Box::new(Pages(pages.clone()))],
                false => Vec::new(),
            };
            let (events, incoming) = mpsc::channel();
            let config = Config {
                sounds_dir: Some(dir.clone()),
                ..config
            };
            let mut bot = Bot::new(config, Logs::none(), events, modules, Vec::new());
            let given: Given = Arc::new(Mutex::new(Vec::new()));
            if player {
                bot.set_player(Box::new(Player(given.clone())));
            }
            commands::take_log();
            commands::take_refusals();
            Rig {
                bot,
                incoming,
                given,
                pages,
                dir,
            }
        }

        /// Gives the command, and its answer if it has one by now.
        fn ding(&mut self, line: &str) -> (Receiver<Response>, Option<Response>) {
            let (reply, answer) = mpsc::channel();
            let request = Request::decode(line.as_bytes()).unwrap();
            assert!(matches!(self.bot.control(request, reply, Instant::now()), Flow::Continue));
            let now = answer.try_recv().ok();
            (answer, now)
        }

        fn pages(&self) -> Vec<String> {
            self.pages.lock().unwrap().clone()
        }

        fn played(&self) -> Vec<PathBuf> {
            self.given.lock().unwrap().iter().map(|(path, _)| path.clone()).collect()
        }

        /// The player says its word on the ding it was given `n`th.
        fn answer(&mut self, n: usize, result: Result<(), String>) {
            let id = self.given.lock().unwrap()[n].1.id();
            assert!(matches!(self.bot.handle(Event::Ding { id, result }), Flow::Continue));
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn error(response: Option<Response>) -> String {
        match response {
            Some(Response::Error(reason)) => reason,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    #[test]
    fn a_web_ding_is_answered_at_once_and_reaches_the_pages() {
        let mut rig = Rig::new("web", false, true);
        assert_eq!(ok(&mut rig.bot, "ding\tbell.ogg\tweb\tweb"), "dinged bell.ogg: web");
        assert_eq!(rig.pages(), ["bell.ogg"]);
        assert_eq!(commands::take_log(), ["control: dinged bell.ogg: web"]);
    }

    #[test]
    fn a_local_ding_is_answered_once_the_player_says_it_plays() {
        let mut rig = Rig::new("local", true, true);
        let (answer, now) = rig.ding("ding\tbell.ogg\tlocal\tweb");
        assert!(now.is_none(), "{now:?}");
        assert_eq!(rig.played(), [rig.dir.join("bell.ogg")]);
        // Nothing went to the pages before the sound plays here.
        assert!(rig.pages().is_empty());
        rig.answer(0, Ok(()));
        assert_eq!(answer.try_recv(), Ok(Response::Ok(Some("dinged bell.ogg: local, web".to_string()))));
        assert_eq!(rig.pages(), ["bell.ogg"]);
        assert_eq!(commands::take_log(), ["control: dinged bell.ogg: local, web"]);
        // A second word on the same ding, such as its deadline, is dropped.
        rig.answer(0, Err("late".to_string()));
        assert_eq!(rig.pages(), ["bell.ogg"]);
        assert!(commands::take_refusals().is_empty());
    }

    #[test]
    fn two_dings_overlap_and_are_answered_each_on_its_own() {
        let mut rig = Rig::new("two", true, false);
        let (first, _) = rig.ding("ding\tbell.ogg\tlocal");
        let (second, _) = rig.ding("ding\tcamera-shutter.wav\tlocal");
        assert_eq!(rig.played(), [rig.dir.join("bell.ogg"), rig.dir.join("camera-shutter.wav")]);
        rig.answer(1, Ok(()));
        assert!(first.try_recv().is_err());
        assert_eq!(
            second.try_recv(),
            Ok(Response::Ok(Some("dinged camera-shutter.wav: local".to_string())))
        );
        rig.answer(0, Ok(()));
        assert_eq!(first.try_recv(), Ok(Response::Ok(Some("dinged bell.ogg: local".to_string()))));
    }

    #[test]
    fn a_ding_the_player_cannot_play_plays_nowhere() {
        let mut rig = Rig::new("fails", true, true);
        let (answer, _) = rig.ding("ding\tbell.ogg\tweb\tlocal");
        rig.answer(0, Err("cannot decode the file: not an Ogg stream".to_string()));
        let reason = match answer.try_recv() {
            Ok(Response::Error(reason)) => reason,
            other => panic!("{other:?}"),
        };
        assert_eq!(reason, "`bell.ogg`: cannot decode the file: not an Ogg stream");
        assert!(rig.pages().is_empty());
        assert_eq!(commands::take_refusals(), [format!("control: ding refused: {reason}")]);
    }

    #[test]
    fn a_player_that_says_nothing_is_given_up_at_its_deadline() {
        let mut rig = Rig::new("deadline", true, true);
        rig.bot.player_deadline = Duration::from_millis(20);
        let (answer, _) = rig.ding("ding\tbell.ogg\tlocal\tweb");
        let event = rig.incoming.recv_timeout(Duration::from_secs(5)).expect("the deadline's word");
        assert!(matches!(&event, Event::Ding { id: 1, result: Err(_) }));
        rig.bot.handle(event);
        let reason = match answer.try_recv() {
            Ok(Response::Error(reason)) => reason,
            other => panic!("{other:?}"),
        };
        assert!(reason.contains("did not answer"), "{reason}");
        assert!(rig.pages().is_empty());
        // The player's word after the deadline changes nothing.
        rig.answer(0, Ok(()));
        assert!(rig.pages().is_empty());
    }

    #[test]
    fn a_sink_that_cannot_be_played_on_refuses_the_ding() {
        // No web interface: not even the machine plays.
        let mut rig = Rig::new("no-web", true, false);
        let reason = error(rig.ding("ding\tbell.ogg\tlocal\tweb").1);
        assert!(reason.contains("`web`") && reason.contains("`[web]`"), "{reason}");
        assert!(rig.played().is_empty());
        assert_eq!(commands::take_refusals(), [format!("control: ding refused: {reason}")]);
        // No player, as in a build without local sounds: not even the pages.
        let mut rig = Rig::new("no-local", false, true);
        let reason = error(rig.ding("ding\tbell.ogg\tweb\tlocal").1);
        assert!(reason.contains("built without") && reason.contains("`local-sound`"), "{reason}");
        assert!(rig.pages().is_empty());
        // The pages alone are played on all the same.
        assert_eq!(ok(&mut rig.bot, "ding\tbell.ogg\tweb"), "dinged bell.ogg: web");
    }

    #[test]
    fn a_file_ding_refuses_is_read_from_nowhere() {
        let mut rig = Rig::new("files", true, true);
        for (file, says) in [
            ("../bell.ogg", "not a path"),
            ("/etc/passwd", "not a path"),
            (".hidden.ogg", "cannot start with `.`"),
            ("tune.mp3", "`.wav`, `.ogg` or `.oga`"),
            ("nope.ogg", "`nope.ogg` is not in the sounds directory"),
        ] {
            let reason = refused(&mut rig.bot, &format!("ding\t{file}\tlocal\tweb"));
            assert!(reason.contains(says), "{file}: {reason}");
        }
        assert!(rig.played().is_empty() && rig.pages().is_empty());
        assert_eq!(commands::take_refusals().len(), 5);
        // A file put there while the bot runs is found.
        std::fs::write(rig.dir.join("nope.ogg"), b"OggS").unwrap();
        assert_eq!(ok(&mut rig.bot, "ding\tnope.ogg\tweb"), "dinged nope.ogg: web");
    }

    #[test]
    fn without_a_sounds_directory_every_ding_is_refused() {
        let mut rig = Rig::new("no-dir", true, true);
        rig.bot.config.sounds_dir = None;
        let reason = refused(&mut rig.bot, "ding\tbell.ogg\tweb");
        assert!(reason.contains("`sounds_dir`"), "{reason}");
        assert!(rig.pages().is_empty());
    }

    #[test]
    fn a_ding_needs_no_grid_and_leaves_an_override_in_place() {
        // Not logged in, RLV on and in override.
        let mut rig = Rig::with("rlv", false, true, rlv_on());
        assert_eq!(ok(&mut rig.bot, "rlv\tmode\toverride"), "rlv: override");
        assert_eq!(ok(&mut rig.bot, "ding\tbell.ogg\tweb"), "dinged bell.ogg: web");
        assert!(ok(&mut rig.bot, "rlv\tstatus").starts_with("rlv: override"));
    }

    #[test]
    fn a_handlers_ding_is_logged_under_its_name_and_its_refusal_is_not() {
        let mut rig = Rig::new("handler", true, true);
        let job = |file: &str| {
            let (reply, answer) = mpsc::channel();
            let request = Request::Ding {
                file: file.to_string(),
                sinks: vec![ding::Sink::Local, ding::Sink::Web],
            };
            let job = Job {
                handler: "imding".to_string(),
                request,
                reply,
                standing: Standing::Held,
            };
            (job, answer)
        };
        let (ding, answer) = job("bell.ogg");
        rig.bot.carry_out_job(ding, Instant::now());
        assert!(commands::take_log().is_empty());
        rig.answer(0, Ok(()));
        assert_eq!(answer.try_recv(), Ok(Response::Ok(Some("dinged bell.ogg: local, web".to_string()))));
        assert_eq!(commands::take_log(), ["handler imding: dinged bell.ogg: local, web"]);
        // A refusal goes back to the handler, which writes it down.
        let (ding, answer) = job("nope.ogg");
        rig.bot.carry_out_job(ding, Instant::now());
        assert!(matches!(answer.try_recv(), Ok(Response::Error(reason)) if reason.contains("`nope.ogg`")));
        assert!(commands::take_log().is_empty());
        assert!(commands::take_refusals().is_empty());
    }
}
