//! `accept` and `decline` of the requests that wait, and `addfriend`'s
//! wait for its folder: what each answers, writes and leaves waiting,
//! however the wait for a folder of the inventory ends.

use super::*;

// ------------------------------------------- the requests and their folders

/// A command that answers a request with a folder of the inventory, which
/// the grid is asked for first.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Filed {
    AcceptInventory,
    /// A `decline inventory` of what an avatar gave: the item is moved to
    /// the Trash after the answer.
    DeclineAvatars,
    /// One of what an object gave, which names no item.
    DeclineObjects,
    AcceptFriend,
}

const FILED: [Filed; 4] = [
    Filed::AcceptInventory,
    Filed::DeclineAvatars,
    Filed::DeclineObjects,
    Filed::AcceptFriend,
];

impl Filed {
    /// Makes its request wait, and gives what the request is called in
    /// the operator log.
    fn arrive(self, rig: &mut Rig) -> String {
        match self {
            Filed::AcceptInventory | Filed::DeclineAvatars => rig.gives(john(), "John Roe", false, false, 1),
            Filed::DeclineObjects => {
                rig.gives(jane(), "Vendor", true, false, 1);
                rig.commands.take_name_lookups();
                rig.janes_name();
            }
            Filed::AcceptFriend => rig.befriends(ann(), "Ann Poe", 0x41),
        }
        rig.calls();
        let told = rig.told();
        let [line] = &told[..] else {
            panic!("{self:?}: one line of its arrival, got {told:?}")
        };
        let (what, _) = line.split_once(": waits; ").expect("the line of a request that waits");
        what.to_string()
    }

    fn kind(self) -> &'static str {
        match self {
            Filed::AcceptFriend => "friend",
            _ => "inventory",
        }
    }

    fn command(self) -> &'static str {
        match self {
            Filed::AcceptInventory | Filed::AcceptFriend => "accept",
            Filed::DeclineAvatars | Filed::DeclineObjects => "decline",
        }
    }

    /// Gives the command as `origin`'s.
    fn give_as(self, rig: &mut Rig, origin: Origin) -> Receiver<Response> {
        let request = match self.command() {
            "accept" => Request::Accept {
                kind: self.kind().to_string(),
                who: None,
                pay: None,
                only: None,
            },
            _ => Request::Decline {
                kind: self.kind().to_string(),
                who: None,
            },
        };
        rig.command_of(origin, request)
    }

    /// What the inventory is asked for.
    fn asked(self) -> What {
        match self {
            Filed::AcceptInventory => What::SystemFolder(inventory::ASSET_NOTECARD),
            Filed::DeclineAvatars | Filed::DeclineObjects => What::FolderOfType(inventory::FOLDER_TRASH),
            Filed::AcceptFriend => What::FolderOfType(inventory::ASSET_CALLING_CARD),
        }
    }

    fn folder(self) -> Uuid {
        match self {
            Filed::AcceptInventory => notecards(),
            Filed::DeclineAvatars | Filed::DeclineObjects => trash(),
            Filed::AcceptFriend => calling_cards(),
        }
    }

    /// What the grid is told once the folder is known.
    fn sent(self) -> Vec<Call> {
        match self {
            Filed::AcceptInventory => vec![Call::AcceptInventory(john(), false, transaction(1), notecards())],
            Filed::DeclineAvatars => vec![
                Call::DeclineInventory(john(), false, transaction(1), trash()),
                Call::Trash(offered_item(1), false, trash()),
            ],
            Filed::DeclineObjects => vec![Call::DeclineInventory(jane(), true, transaction(1), trash())],
            Filed::AcceptFriend => vec![Call::AnswerFriendship(ann(), transaction(0x41), calling_cards(), true)],
        }
    }

    /// The answer once the grid has been told.
    fn answered(self) -> String {
        match self {
            Filed::AcceptInventory => format!("accepted notecard Rules from John Roe <{}>", john()),
            Filed::DeclineAvatars => format!("declined notecard Rules from John Roe <{}>, and moved it to the Trash", john()),
            Filed::DeclineObjects => format!("declined notecard Rules from the object \"Vendor\" of Jane Doe <{}>", jane()),
            Filed::AcceptFriend => format!("accepted the friendship offer from Ann Poe <{}>", ann()),
        }
    }

    /// The line of the operator's command once the grid has been told.
    fn line(self, what: &str) -> String {
        let done = match self {
            Filed::AcceptInventory | Filed::AcceptFriend => "accepted",
            Filed::DeclineAvatars => "declined, and moved to the Trash",
            Filed::DeclineObjects => "declined",
        };
        format!("control: {} {}: {what}: {done}", self.command(), self.kind())
    }
}

/// How the wait of a request for its folder ends.
#[derive(Debug, Clone, Copy, PartialEq)]
enum FolderEnd {
    Comes,
    /// The folder comes while the avatar is in no region.
    ComesWithoutGrid,
    /// The inventory answers with something that is no folder.
    SomethingElse,
    /// The worker gives a reason.
    Reason,
    /// The worker says the time ran out.
    TimedOut,
    /// The worker does not answer, and is given up on.
    GivenUp,
    SimulatorChanged,
    Lost,
    /// The folder comes, and the grid refuses the answer that names it.
    Refused,
}

const FOLDER_ENDS: [FolderEnd; 9] = [
    FolderEnd::Comes,
    FolderEnd::ComesWithoutGrid,
    FolderEnd::SomethingElse,
    FolderEnd::Reason,
    FolderEnd::TimedOut,
    FolderEnd::GivenUp,
    FolderEnd::SimulatorChanged,
    FolderEnd::Lost,
    FolderEnd::Refused,
];

/// The ends of the wait in which no answer goes out to the grid, and the
/// session goes on.
const FOLDER_FAILS: [FolderEnd; 7] = [
    FolderEnd::ComesWithoutGrid,
    FolderEnd::SomethingElse,
    FolderEnd::Reason,
    FolderEnd::TimedOut,
    FolderEnd::GivenUp,
    FolderEnd::SimulatorChanged,
    FolderEnd::Refused,
];

/// Why a command whose folder did not come in time is refused.
fn no_folder_in_time() -> String {
    format!(
        "the grid did not say within {} s which folder the offer goes into",
        inventory::LIMIT.as_secs()
    )
}

impl Rig {
    /// Ends the wait for the folder job `id`, whose deadline is
    /// `deadline`, as `end` says; gives why the command is refused, if
    /// it is. Checks that `tick` gives up on the worker `JOB_GRACE` after
    /// `deadline` and not before.
    fn end_folder(&mut self, id: u64, end: FolderEnd, folder: Uuid, deadline: Instant, answer: &Receiver<Response>) -> Option<String> {
        match end {
            FolderEnd::Comes => {
                self.answer(id, Ok(Outcome::Folder(folder)));
                None
            }
            FolderEnd::ComesWithoutGrid => {
                self.commands
                    .inventory_answer(id, Ok(Outcome::Folder(folder)), None::<&mut FakeGrid>, self.now);
                Some(NOT_CONNECTED.to_string())
            }
            FolderEnd::SomethingElse => {
                self.answer(id, Ok(Outcome::Items(Vec::new())));
                Some("the inventory answered something else than a folder".to_string())
            }
            FolderEnd::Reason => {
                self.answer(id, Err(Failed::Reason("the grid said no".into())));
                Some("the grid said no".to_string())
            }
            FolderEnd::TimedOut => {
                self.answer(id, Err(Failed::TimedOut));
                Some(no_folder_in_time())
            }
            FolderEnd::GivenUp => {
                self.commands.tick(deadline + JOB_GRACE - Duration::from_millis(1));
                not_answered(answer);
                self.commands.tick(deadline + JOB_GRACE);
                Some(no_folder_in_time())
            }
            FolderEnd::SimulatorChanged => {
                self.commands.simulator_changed();
                Some("the avatar changed simulator while the inventory was being read".to_string())
            }
            FolderEnd::Lost => {
                self.commands.session_lost();
                Some("the session was lost".to_string())
            }
            FolderEnd::Refused => {
                // The stand-in refuses every call while it is offline.
                self.grid.offline = true;
                self.answer(id, Ok(Outcome::Folder(folder)));
                self.grid.offline = false;
                Some(NOT_CONNECTED.to_string())
            }
        }
    }

    /// The numbers of the requests that wait, in their order.
    fn numbers(&mut self) -> Vec<String> {
        self.waiting_lines().iter().map(|fields| fields[0].clone()).collect()
    }
}

#[test]
fn a_requests_wait_for_its_folder_ends_each_way_it_can() {
    for filed in FILED {
        for end in FOLDER_ENDS {
            let mut rig = Rig::new();
            let what = filed.arrive(&mut rig);
            take_refusals();
            let answer = filed.give_as(&mut rig, Origin::Operator);
            let deadline = rig.now + inventory::LIMIT;
            let id = match &std::mem::take(&mut rig.grid.jobs)[..] {
                [(id, asked_by, what)] => {
                    assert_eq!((*asked_by, what), (deadline, &filed.asked()), "{filed:?} {end:?}");
                    *id
                }
                other => panic!("{filed:?} {end:?}: one job, got {other:?}"),
            };
            // Nothing goes out, and nothing is said, before the folder is known.
            not_answered(&answer);
            assert_eq!((rig.calls(), rig.told()), (vec![], vec![]), "{filed:?} {end:?}");
            assert_eq!(
                rig.waiting(),
                [] as [&str; 0],
                "{filed:?} {end:?}: out while its folder is looked for"
            );
            assert_eq!(rig.commands.next_deadline(), Some(deadline + JOB_GRACE), "{filed:?} {end:?}");

            let refused = rig.end_folder(id, end, filed.folder(), deadline, &answer);
            match &refused {
                None => {
                    assert_eq!(rig.calls(), filed.sent(), "{filed:?}");
                    assert_eq!(answered_once(&answer), Response::Ok(Some(filed.answered())), "{filed:?}");
                    assert_eq!(rig.told(), [filed.line(&what)], "{filed:?}");
                    assert_eq!(take_refusals(), [] as [String; 0], "{filed:?}");
                    assert_eq!(rig.waiting(), [] as [&str; 0], "{filed:?}");
                }
                Some(reason) => {
                    assert_eq!(rig.calls(), [], "{filed:?} {end:?}");
                    assert_eq!(answered_once(&answer), Response::Error(reason.clone()), "{filed:?} {end:?}");
                    let line = format!("control: {} refused: {reason}", filed.command());
                    assert_eq!(take_refusals(), [line], "{filed:?} {end:?}");
                    assert_eq!(rig.told(), [] as [String; 0], "{filed:?} {end:?}");
                    // It waits again under its number, but not past the session.
                    let numbers = match end {
                        FolderEnd::Lost => vec![],
                        _ => vec!["1".to_string()],
                    };
                    assert_eq!(rig.numbers(), numbers, "{filed:?} {end:?}");
                }
            }
            assert_eq!(rig.commands.take_arrivals(), [], "{filed:?} {end:?}");
            assert_eq!(rig.commands.next_deadline(), None, "{filed:?} {end:?}");
            assert!(rig.commands.tasks.is_empty(), "{filed:?} {end:?}");
            // A folder that comes after all is nobody's.
            rig.answer(id, Ok(Outcome::Folder(filed.folder())));
            assert_eq!((rig.calls(), rig.grid.jobs.len()), (vec![], 0), "{filed:?} {end:?}");
            assert_eq!((take_refusals(), rig.told()), (vec![], vec![]), "{filed:?} {end:?}");
            assert!(!rig.commands.take_manual(), "{filed:?} {end:?}");
        }
    }
}

// ------------------------------------------ what is answered in the call

#[test]
fn an_accept_tp_is_written_in_its_call_and_answered_when_the_teleport_ends() {
    // The avatar arrives.
    let mut rig = Rig::new();
    take_refusals();
    rig.offer(jane(), "Jane Doe", lure(1));
    rig.told();
    let answer = rig.accept("tp", None);
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    assert_eq!(
        rig.told(),
        [format!("control: accept tp: teleport offer from Jane Doe <{}>: accepted", jane())]
    );
    assert_eq!(
        rig.commands.take_moves(),
        [Move {
            kind: MoveKind::Tp,
            origin: Origin::Operator,
            to: None,
            object: None,
        }]
    );
    not_answered(&answer);
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    rig.commands.arrived("Elsewhere");
    assert_eq!(answered_once(&answer), Response::Ok(Some("arrived in Elsewhere".into())));
    assert_eq!(take_refusals(), [] as [String; 0]);
    assert!(rig.commands.tasks.is_empty());

    // The teleport fails, is superseded, or the session goes; the
    // `tp` that supersedes it waits on.
    type Ends = fn(&mut Rig) -> (&'static str, usize);
    let ends: [Ends; 3] = [
        |rig| {
            assert!(rig.commands.teleport_failed("the offer has expired").is_some());
            ("the offer has expired", 0)
        },
        |rig| {
            rig.tp(&["128", "128", "25", "Elsewhere"]);
            ("superseded by a newer teleport", 1)
        },
        |rig| {
            rig.commands.session_lost();
            ("the session was lost", 0)
        },
    ];
    for end in ends {
        let mut rig = Rig::new();
        rig.offer(jane(), "Jane Doe", lure(1));
        rig.told();
        take_refusals();
        let answer = rig.accept("tp", None);
        assert_eq!(rig.told().len(), 1);
        let (reason, left) = end(&mut rig);
        assert_eq!(answered_once(&answer), Response::Error(reason.into()));
        assert_eq!(take_refusals(), [format!("control: tp refused: {reason}")]);
        assert_eq!(rig.told(), [] as [String; 0]);
        // The offer is used: it does not wait again.
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        assert_eq!(rig.commands.tasks.len(), left, "{reason}");
    }
}

#[test]
fn an_accept_of_a_script_an_experience_or_a_request_to_come_is_answered_in_its_call() {
    let mut rig = Rig::new();
    take_refusals();
    // A script's request.
    rig.janes_asks(ball(), ANIM);
    rig.told();
    let answer = rig.accept("anim", None);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    let granted = format!("granted Dance Ball <{}> of Jane Doe <{}>: ", ball(), jane());
    assert!(matches!(answered_once(&answer), Response::Ok(Some(text)) if text.starts_with(&granted)));
    let told = rig.told();
    assert!(
        told.len() == 1
            && told[0].starts_with("control: accept anim: permission request (anim) from Dance Ball")
            && told[0].ends_with(": accepted"),
        "{told:?}"
    );
    // An experience's.
    rig.invites_into(ball(), EXPERIENCE, realms());
    rig.owned(ball(), jane(), Uuid::nil());
    rig.named(realms(), Some("Linden Realms"));
    rig.calls();
    rig.told();
    let answer = rig.accept("experience", None);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), EXPERIENCE)]);
    assert!(matches!(answered_once(&answer), Response::Ok(Some(text)) if text.starts_with("allowed the experience \"Linden Realms\"")));
    let told = rig.told();
    assert!(
        told.len() == 1 && told[0].starts_with("control: accept experience: ") && told[0].ends_with(": accepted"),
        "{told:?}"
    );
    // A request to be teleported here.
    rig.asks_to_come(jane(), "Jane Doe");
    rig.told();
    let answer = rig.accept("tprequest", None);
    assert_eq!(rig.calls(), [Call::OfferTp(jane(), "Join me in Home".into())]);
    assert_eq!(
        answered_once(&answer),
        Response::Ok(Some(format!("offered Jane Doe <{}> a teleport", jane())))
    );
    let told = rig.told();
    assert!(
        told.len() == 1 && told[0].starts_with("control: accept tprequest: ") && told[0].ends_with(": accepted"),
        "{told:?}"
    );
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    assert_eq!((take_refusals(), rig.grid.jobs.len()), (vec![], 0));
    assert!(rig.commands.tasks.is_empty());
}

/// A kind of request, and how one of it begins to wait.
type Arrives = (&'static str, fn(&mut Rig));

/// A request of each kind that `decline` answers in its call, and how it
/// begins to wait.
fn declined_at_once() -> Vec<Arrives> {
    vec![
        ("tp", |rig| rig.offer(jane(), "Jane Doe", lure(1))),
        ("tprequest", |rig| rig.asks_to_come(ann(), "Ann Poe")),
        ("friend", |rig| rig.befriends(ann(), "Ann Poe", 0x41)),
        ("anim", |rig| rig.janes_asks(ball(), ANIM)),
        ("experience", |rig| {
            rig.invites_into(ball(), EXPERIENCE, realms());
            rig.owned(ball(), jane(), Uuid::nil());
            rig.named(realms(), Some("Linden Realms"));
        }),
    ]
}

#[test]
fn a_decline_of_each_kind_but_an_inventory_offer_is_answered_in_its_call() {
    for (kind, arrive) in declined_at_once() {
        let mut rig = Rig::new();
        take_refusals();
        arrive(&mut rig);
        rig.calls();
        rig.told();
        let answer = rig.decline(kind, None);
        assert!(
            matches!(answered_once(&answer), Response::Ok(Some(text)) if text.starts_with("declined the ")),
            "{kind}"
        );
        let told = rig.told();
        assert!(
            told.len() == 1 && told[0].starts_with(&format!("control: decline {kind}: ")) && told[0].ends_with(": declined"),
            "{kind}: {told:?}"
        );
        assert_eq!(rig.waiting(), [] as [&str; 0], "{kind}");
        assert_eq!((take_refusals(), rig.grid.jobs.len()), (vec![], 0), "{kind}");
        assert!(rig.commands.tasks.is_empty(), "{kind}");
    }
}

/// Every kind of request that `accept` and `decline` answer, and how it
/// begins to wait.
fn every_kind() -> Vec<Arrives> {
    let mut kinds = declined_at_once();
    kinds.push(("inventory", |rig| rig.gives(john(), "John Roe", false, false, 1)));
    kinds
}

#[test]
fn an_accept_or_a_decline_refused_in_its_call_leaves_the_request_where_it_was() {
    for (kind, arrive) in every_kind() {
        for command in ["accept", "decline"] {
            let give = |rig: &mut Rig, who: Option<&str>| match command {
                "accept" => rig.accept(kind, who),
                _ => rig.decline(kind, who),
            };
            let mut rig = Rig::new();
            take_refusals();
            // None waits.
            let reason = error(&give(&mut rig, None));
            assert!(
                reason.starts_with("no ") && reason.ends_with(" waits"),
                "{command} {kind}: {reason}"
            );
            assert_eq!(take_refusals(), [format!("control: {command} refused: {reason}")]);
            // Another request waits first, then this one.
            rig.gives(jane(), "Jane Doe", false, false, 9);
            arrive(&mut rig);
            rig.calls();
            rig.told();
            rig.commands.take_arrivals();
            let before = (rig.numbers(), rig.waiting());
            // Without a grid, and with one that refuses what it is asked.
            let (reply, answer) = mpsc::channel();
            let request = match command {
                "accept" => Request::Accept {
                    kind: kind.to_string(),
                    who: None,
                    pay: None,
                    only: None,
                },
                _ => Request::Decline {
                    kind: kind.to_string(),
                    who: None,
                },
            };
            rig.commands.handle(request, reply, None::<&mut FakeGrid>, rig.now);
            assert_eq!(answered_once(&answer), Response::Error(NOT_CONNECTED.into()), "{command} {kind}");
            let line = format!("control: {command} refused: {NOT_CONNECTED}");
            assert_eq!(take_refusals(), std::slice::from_ref(&line), "{command} {kind}");
            rig.grid.offline = true;
            let offline = answered_once(&give(&mut rig, None));
            rig.grid.offline = false;
            if (command, kind) == ("decline", "tprequest") {
                // A viewer sends nothing for it: nothing can refuse it.
                assert!(matches!(offline, Response::Ok(Some(text)) if text.starts_with("declined the request of")));
                assert_eq!(rig.numbers(), ["1"]);
                continue;
            }
            assert_eq!(offline, Response::Error(NOT_CONNECTED.into()), "{command} {kind}");
            assert_eq!(take_refusals(), [line], "{command} {kind}");
            assert_eq!((rig.numbers(), rig.waiting()), before, "{command} {kind}");
            assert_eq!(
                (rig.calls(), rig.told(), rig.commands.take_arrivals()),
                (vec![], vec![], vec![]),
                "{command} {kind}"
            );
            assert_eq!((rig.grid.jobs.len(), rig.commands.take_put_back()), (0, vec![]), "{command} {kind}");
            assert!(rig.commands.tasks.is_empty(), "{command} {kind}");
        }
    }
}

#[test]
fn an_accept_a_restriction_bars_leaves_the_request_where_it_was() {
    let mut rig = Rig::new();
    take_refusals();
    rig.offer(jane(), "Jane Doe", lure(1));
    rig.janes_asks(ball(), ATTACH);
    rig.told();
    rig.hold(&["tplure", "denypermission"]);
    let before = (rig.numbers(), rig.waiting());
    let tp = held_back(&rig.accept("tp", None), "tplure");
    let attach = held_back(&rig.accept("attach", None), "denypermission");
    assert_eq!(
        take_refusals(),
        [
            format!("control: accept refused: {tp}"),
            format!("control: accept refused: {attach}")
        ]
    );
    assert_eq!((rig.numbers(), rig.waiting()), before);
    assert_eq!((rig.calls(), rig.told(), rig.commands.take_arrivals()), (vec![], vec![], vec![]));
    assert!(rig.commands.take_moves().is_empty());
}

#[test]
fn an_inventory_offer_whose_folder_cannot_be_asked_for_stays_where_it_was() {
    for command in ["accept", "decline"] {
        let mut rig = Rig::new();
        take_refusals();
        rig.gives(john(), "John Roe", false, false, 1);
        rig.gives(jane(), "Jane Doe", false, false, 2);
        rig.told();
        rig.commands.take_arrivals();
        rig.grid.no_inventory = true;
        let answer = match command {
            "accept" => rig.accept("inventory", Some("John Roe")),
            _ => rig.decline("inventory", Some("John Roe")),
        };
        assert_eq!(answered_once(&answer), Response::Error(inventory::NO_SERVICE.into()));
        assert_eq!(take_refusals(), [format!("control: {command} refused: {}", inventory::NO_SERVICE)]);
        assert_eq!(rig.numbers(), ["1", "2"]);
        assert_eq!((rig.calls(), rig.told(), rig.commands.take_arrivals()), (vec![], vec![], vec![]));
        assert!(rig.commands.tasks.is_empty());
    }
}

// ------------------------------------------------------------ the order

impl Rig {
    /// Gives `request` as the operator's, answered on `reply`.
    fn command_on(&mut self, request: Request, reply: &mpsc::Sender<Response>) {
        self.commands.handle(request, reply.clone(), Some(&mut self.grid), self.now);
    }
}

#[test]
fn what_one_call_refuses_comes_kind_by_kind() {
    type Ends = fn(&mut Rig) -> String;
    let ends: [(&str, Ends); 3] = [
        ("given up", |rig| {
            rig.commands.tick(rig.now + inventory::LIMIT + JOB_GRACE);
            no_folder_in_time()
        }),
        ("simulator", |rig| {
            rig.commands.simulator_changed();
            "the avatar changed simulator while the inventory was being read".to_string()
        }),
        ("lost", |rig| {
            rig.commands.session_lost();
            "the session was lost".to_string()
        }),
    ];
    for (name, end) in ends {
        let mut rig = Rig::new();
        rig.gives(john(), "John Roe", false, false, 1);
        rig.gives(jane(), "Jane Doe", false, false, 2);
        rig.befriends(ann(), "Ann Poe", 0x41);
        rig.told();
        take_refusals();
        // Given in an order that is not the order of the kinds, all
        // answered on one channel.
        let (reply, answers) = mpsc::channel();
        rig.command_on(
            Request::AddFriend {
                to: john().to_string(),
                message: String::new(),
            },
            &reply,
        );
        for request in [
            Request::Accept {
                kind: "friend".into(),
                who: None,
                pay: None,
                only: None,
            },
            Request::Inventory(vec![]),
            Request::Decline {
                kind: "inventory".into(),
                who: None,
            },
            Request::Accept {
                kind: "inventory".into(),
                who: None,
                pay: None,
                only: None,
            },
        ] {
            rig.command_on(request, &reply);
        }
        drop(reply);
        assert_eq!(rig.grid.jobs.len(), 5, "{name}");
        assert!(answers.try_recv().is_err(), "{name}");
        let reason = end(&mut rig);
        let listing = match name {
            "given up" => "the listing took longer than 50 s; name a folder to list less of the inventory".to_string(),
            _ => reason.clone(),
        };
        // The inventory's command first, the offer of friendship last, the
        // requests being answered between them in an order of their own.
        let refused = take_refusals();
        assert_eq!(refused.len(), 5, "{name}: {refused:?}");
        assert_eq!(refused[0], format!("control: inventory refused: {listing}"), "{name}");
        assert_eq!(refused[4], format!("control: addfriend refused: {reason}"), "{name}");
        let mut between = refused[1..4].to_vec();
        between.sort();
        assert_eq!(
            between,
            [
                format!("control: accept refused: {reason}"),
                format!("control: accept refused: {reason}"),
                format!("control: decline refused: {reason}"),
            ],
            "{name}"
        );
        let answered: Vec<Response> = answers.try_iter().collect();
        let mut expected = vec![Response::Error(listing)];
        expected.extend(std::iter::repeat_n(Response::Error(reason.clone()), 4));
        assert_eq!(answered, expected, "{name}");
        // The requests wait again, under their numbers, but not past the session.
        let numbers: Vec<String> = match name {
            "lost" => vec![],
            _ => ["1", "2", "3"].map(String::from).to_vec(),
        };
        assert_eq!(rig.numbers(), numbers, "{name}");
        assert_eq!((rig.calls(), rig.told()), (vec![], vec![]), "{name}");
        assert!(rig.commands.tasks.is_empty(), "{name}");
        assert_eq!(rig.commands.next_deadline(), None, "{name}");
    }
}

// --------------------------------------------- the place a request keeps

#[test]
fn a_request_whose_folder_fails_keeps_its_place_among_three() {
    for end in FOLDER_FAILS {
        let mut rig = Rig::new();
        for byte in [4, 5, 6] {
            rig.gives(john(), "John Roe", false, false, byte);
        }
        rig.told();
        rig.commands.take_arrivals();
        let before = rig.waiting();
        assert_eq!(rig.numbers(), ["1", "2", "3"]);
        let answer = rig.accept("inventory", Some("#2"));
        let (id, _) = rig.job();
        assert_eq!(rig.numbers(), ["1", "3"], "{end:?}");
        let refused = rig.end_folder(id, end, notecards(), rig.now + inventory::LIMIT, &answer);
        assert_eq!(answered_once(&answer), Response::Error(refused.unwrap()), "{end:?}");
        assert_eq!(rig.numbers(), ["1", "2", "3"], "{end:?}");
        assert_eq!(rig.waiting(), before, "{end:?}");
        assert_eq!(rig.commands.take_arrivals(), [], "{end:?}");
        assert_eq!(rig.calls(), [], "{end:?}");
        take_refusals();
    }
}

#[test]
fn two_accepts_given_one_after_the_other_take_two_offers() {
    let mut rig = Rig::new();
    rig.gives(john(), "John Roe", false, false, 1);
    rig.gives(jane(), "Jane Doe", false, false, 2);
    let first = rig.accept("inventory", None);
    let second = rig.accept("inventory", None);
    let jobs = std::mem::take(&mut rig.grid.jobs);
    assert_eq!(jobs.len(), 2);
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    // The worker answers the second first.
    rig.answer(jobs[1].0, Ok(Outcome::Folder(notecards())));
    assert_eq!(rig.calls(), [Call::AcceptInventory(john(), false, transaction(1), notecards())]);
    assert_eq!(
        answered_once(&second),
        Response::Ok(Some(format!("accepted notecard Rules from John Roe <{}>", john())))
    );
    not_answered(&first);
    rig.answer(jobs[0].0, Ok(Outcome::Folder(notecards())));
    assert_eq!(rig.calls(), [Call::AcceptInventory(jane(), false, transaction(2), notecards())]);
    assert_eq!(
        answered_once(&first),
        Response::Ok(Some(format!("accepted notecard Rules from Jane Doe <{}>", jane())))
    );

    // With one offer waiting, the second finds none.
    let mut rig = Rig::new();
    rig.gives(john(), "John Roe", false, false, 1);
    take_refusals();
    let first = rig.accept("inventory", None);
    let second = rig.accept("inventory", None);
    assert_eq!(
        answered_once(&second),
        Response::Error("no request of kind `inventory` waits".into())
    );
    assert_eq!(take_refusals(), ["control: accept refused: no request of kind `inventory` waits"]);
    rig.files();
    assert_eq!(rig.calls(), [Call::AcceptInventory(john(), false, transaction(1), notecards())]);
    assert!(matches!(answered_once(&first), Response::Ok(Some(_))));
}

#[test]
fn a_decline_and_an_accept_under_way_at_once_are_each_answered_for_their_own() {
    for decline_first in [true, false] {
        let mut rig = Rig::new();
        rig.gives(john(), "John Roe", false, false, 1);
        rig.gives(jane(), "Jane Doe", false, false, 2);
        let declined = rig.decline("inventory", Some("John Roe"));
        let accepted = rig.accept("inventory", Some("Jane Doe"));
        let jobs = std::mem::take(&mut rig.grid.jobs);
        assert_eq!(jobs[0].2, What::FolderOfType(inventory::FOLDER_TRASH));
        assert_eq!(jobs[1].2, What::SystemFolder(inventory::ASSET_NOTECARD));
        let decline = |rig: &mut Rig| {
            rig.answer(jobs[0].0, Ok(Outcome::Folder(trash())));
            assert_eq!(
                rig.calls(),
                [
                    Call::DeclineInventory(john(), false, transaction(1), trash()),
                    Call::Trash(offered_item(1), false, trash())
                ]
            );
        };
        let accept = |rig: &mut Rig| {
            rig.answer(jobs[1].0, Ok(Outcome::Folder(notecards())));
            assert_eq!(rig.calls(), [Call::AcceptInventory(jane(), false, transaction(2), notecards())]);
        };
        if decline_first {
            decline(&mut rig);
            not_answered(&accepted);
            accept(&mut rig);
        } else {
            accept(&mut rig);
            not_answered(&declined);
            decline(&mut rig);
        }
        assert_eq!(
            answered_once(&declined),
            Response::Ok(Some(format!(
                "declined notecard Rules from John Roe <{}>, and moved it to the Trash",
                john()
            )))
        );
        assert_eq!(
            answered_once(&accepted),
            Response::Ok(Some(format!("accepted notecard Rules from Jane Doe <{}>", jane())))
        );
        assert_eq!(rig.waiting(), [] as [&str; 0]);
    }
}

// ------------------------------------------- what is kept as found

#[test]
fn an_accept_tp_is_written_when_it_is_taken_and_one_of_a_folder_when_the_answer_has_gone_out() {
    let mut rig = Rig::new();
    rig.offer(jane(), "Jane Doe", lure(1));
    rig.told();
    let tp = rig.accept("tp", None);
    // Before the avatar has gone anywhere.
    assert_eq!(rig.told().len(), 1);
    not_answered(&tp);
    for filed in [Filed::AcceptInventory, Filed::AcceptFriend] {
        let what = filed.arrive(&mut rig);
        let answer = filed.give_as(&mut rig, Origin::Operator);
        assert_eq!(rig.told(), [] as [String; 0], "{filed:?}");
        let (id, _) = rig.job();
        rig.answer(id, Ok(Outcome::Folder(filed.folder())));
        assert_eq!(rig.told(), [filed.line(&what)], "{filed:?}");
        ok(&answer);
        rig.calls();
    }
}

#[test]
fn a_handlers_accept_left_waiting_is_noted_only_when_its_folder_fails() {
    let handler = HELD;
    // Its folder fails: noted, and its refusal is not written.
    for end in [FolderEnd::Reason, FolderEnd::GivenUp, FolderEnd::SimulatorChanged] {
        for filed in [Filed::AcceptInventory, Filed::AcceptFriend] {
            let mut rig = Rig::new();
            filed.arrive(&mut rig);
            take_refusals();
            let answer = filed.give_as(&mut rig, handler);
            let (id, _) = rig.job();
            rig.end_folder(id, end, filed.folder(), rig.now + inventory::LIMIT, &answer);
            assert!(matches!(answered_once(&answer), Response::Error(_)), "{filed:?} {end:?}");
            assert_eq!(rig.commands.take_put_back(), [1], "{filed:?} {end:?}");
            assert_eq!(take_refusals(), [] as [String; 0], "{filed:?} {end:?}");
            assert_eq!(rig.told(), [] as [String; 0], "{filed:?} {end:?}");
        }
    }
    // Refused in the call that gave it: not noted.
    let mut rig = Rig::new();
    Filed::AcceptInventory.arrive(&mut rig);
    rig.grid.offline = true;
    let answer = Filed::AcceptInventory.give_as(&mut rig, handler);
    assert_eq!(answered_once(&answer), Response::Error(NOT_CONNECTED.into()));
    assert_eq!(rig.commands.take_put_back(), [] as [u64; 0]);
    assert_eq!(rig.numbers(), ["1"]);
    // Left waiting by a handler's decline: not noted either.
    rig.grid.offline = false;
    let answer = Filed::DeclineAvatars.give_as(&mut rig, handler);
    let (id, _) = rig.job();
    rig.answer(id, Err(Failed::Reason("no Trash".into())));
    assert_eq!(answered_once(&answer), Response::Error("no Trash".into()));
    assert_eq!(rig.commands.take_put_back(), [] as [u64; 0]);
    assert_eq!(rig.numbers(), ["1"]);
    assert_eq!(take_refusals(), [] as [String; 0]);
}

#[test]
fn a_handlers_addfriend_without_a_folder_is_written_as_refused_however_it_gets_none() {
    for end in [
        FolderEnd::Reason,
        FolderEnd::SomethingElse,
        FolderEnd::SimulatorChanged,
        FolderEnd::Refused,
    ] {
        let mut rig = Rig::new();
        take_refusals();
        let (answer, id, deadline) = rig.asking_friendship_as(HELD);
        let reason = rig.end_folder(id, end, calling_cards(), deadline, &answer).unwrap();
        assert_eq!(answered_once(&answer), Response::Error(reason.clone()), "{end:?}");
        assert_eq!(take_refusals(), [format!("handler: addfriend refused: {reason}")], "{end:?}");
    }
}

#[test]
fn an_accept_friend_whose_folder_is_given_up_on_is_refused_in_the_words_of_an_offer() {
    let mut rig = Rig::new();
    Filed::AcceptFriend.arrive(&mut rig);
    take_refusals();
    let answer = rig.accept("friend", None);
    let (id, _) = rig.job();
    let reason = rig.end_folder(id, FolderEnd::GivenUp, calling_cards(), rig.now + inventory::LIMIT, &answer);
    assert_eq!(reason, Some(no_folder_in_time()));
    assert_eq!(answered_once(&answer), Response::Error(no_folder_in_time()));
    assert!(no_folder_in_time().ends_with("which folder the offer goes into"));
    assert_eq!(take_refusals(), [format!("control: accept refused: {}", no_folder_in_time())]);
}

// ------------------------------------------------- what nothing reaches

#[test]
fn what_rlv_has_the_bot_accept_asks_the_inventory_nothing() {
    let mut rig = Rig::new();
    rig.gives(john(), "John Roe", false, false, 1);
    rig.befriends(ann(), "Ann Poe", 0x41);
    rig.told();
    rig.commands.take_arrivals();
    rig.hold(&["accepttp", "acceptpermission"]);
    // A teleport offer RLV has the bot accept.
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    assert_eq!(
        rig.commands.take_moves(),
        [Move {
            kind: MoveKind::Tp,
            origin: Origin::Bot,
            to: None,
            object: None,
        }]
    );
    assert_eq!(
        rig.told(),
        [format!(
            "teleport offer from Jane Doe <{}>: accepted for RLV, which holds `accepttp`",
            jane()
        )]
    );
    // A script's request RLV has the bot grant.
    rig.janes_asks(ball(), ATTACH);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ATTACH)]);
    assert_eq!(
        rig.told(),
        [format!(
            "permission request (attach) from Dance Ball <{}> of Jane Doe <{}>: accepted for RLV, which holds `acceptpermission`",
            ball(),
            jane()
        )]
    );
    // Neither asked for a folder, and what waited waits on.
    assert_eq!(rig.grid.jobs.len(), 0);
    assert_eq!(rig.numbers(), ["1", "2"]);
    assert!(rig.commands.tasks.is_empty());
    assert_eq!(rig.commands.next_deadline(), None);
    assert_eq!(rig.commands.take_arrivals(), []);
}

impl Rig {
    /// Whether an offer of friendship waits for its folder.
    pub(super) fn befriending(&self) -> bool {
        self.commands.jobs.values().any(|wait| wait.whose == Whose::Friendship)
    }
}

#[test]
fn nothing_waits_is_false_while_an_addfriend_waits_for_its_folder() {
    let mut rig = Rig::new();
    let answer = rig.addfriend(&ann().to_string(), "");
    let (id, _) = rig.job();
    assert!(!rig.nothing_waits());
    rig.answer(id, Ok(Outcome::Folder(calling_cards())));
    ok(&answer);
    assert!(rig.nothing_waits());
}

// --------------------------------------- whose command it is, across a wait

#[test]
fn an_accept_stays_whose_it_is_across_its_wait_for_a_folder() {
    let mut rig = Rig::new();
    let inventory_offer = Filed::AcceptInventory.arrive(&mut rig);
    let friendship_offer = Filed::AcceptFriend.arrive(&mut rig);
    take_refusals();
    let handlers = Filed::AcceptInventory.give_as(&mut rig, HELD);
    let (handlers_job, _) = rig.job();
    let operators = Filed::AcceptFriend.give_as(&mut rig, Origin::Operator);
    let (operators_job, _) = rig.job();
    // A command of the operator's meanwhile.
    assert_eq!(ok(&rig.say("hello")), None);
    assert_eq!(rig.calls(), [Call::Say(0, SAY, "hello".into())]);
    assert_eq!(rig.told(), ["control: said on channel 0: hello"]);
    rig.answer(handlers_job, Ok(Outcome::Folder(notecards())));
    assert_eq!(rig.calls(), Filed::AcceptInventory.sent());
    assert_eq!(rig.told(), [] as [String; 0], "a handler says in its own words what it accepted");
    assert_eq!(answered_once(&handlers), Response::Ok(Some(Filed::AcceptInventory.answered())));
    rig.answer(operators_job, Ok(Outcome::Folder(calling_cards())));
    assert_eq!(rig.calls(), Filed::AcceptFriend.sent());
    assert_eq!(rig.told(), [Filed::AcceptFriend.line(&friendship_offer)]);
    assert_eq!(answered_once(&operators), Response::Ok(Some(Filed::AcceptFriend.answered())));
    assert!(!inventory_offer.is_empty());
    assert_eq!(take_refusals(), [] as [String; 0]);
}

#[test]
fn an_exempt_accept_tp_is_not_barred_and_its_move_is_its_givers() {
    let mut rig = Rig::new();
    rig.offer(jane(), "Jane Doe", lure(1));
    rig.hold(&["tplure"]);
    held_back(&rig.accept("tp", None), "tplure");
    assert_eq!(rig.calls(), []);
    let answer = rig.exempt(Request::Accept {
        kind: "tp".into(),
        who: None,
        pay: None,
        only: None,
    });
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    assert_eq!(
        rig.commands.take_moves(),
        [Move {
            kind: MoveKind::Tp,
            origin: Origin::Exempt,
            to: None,
            object: None,
        }]
    );
    rig.commands.arrived("Elsewhere");
    assert_eq!(answered_once(&answer), Response::Ok(Some("arrived in Elsewhere".into())));
    // A handler's is noted as the handler's.
    rig.lift_all();
    rig.offer(jane(), "Jane Doe", lure(2));
    let answer = rig.command_of(
        HELD,
        Request::Accept {
            kind: "tp".into(),
            who: None,
            pay: None,
            only: None,
        },
    );
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(2))]);
    assert_eq!(
        rig.commands.take_moves(),
        [Move {
            kind: MoveKind::Tp,
            origin: HELD,
            to: None,
            object: None,
        }]
    );
    rig.commands.arrived("Elsewhere");
    ok(&answer);
}

// ------------------------------------------- the five at each of their waits

impl Rig {
    /// An `accept tp`, an `accept inventory`, an `accept friend`, a
    /// `decline inventory` and an `addfriend`, each brought to its wait,
    /// with their requests numbered 1 to 4; their answers in that order.
    fn the_five(&mut self) -> [Receiver<Response>; 5] {
        self.offer(jane(), "Jane Doe", lure(1));
        self.gives(john(), "John Roe", false, false, 2);
        self.befriends(ann(), "Ann Poe", 0x41);
        self.gives(jane(), "Jane Doe", false, false, 3);
        self.told();
        self.commands.take_arrivals();
        take_refusals();
        let answers = [
            self.accept("tp", None),
            self.accept("inventory", Some("John Roe")),
            self.accept("friend", None),
            self.decline("inventory", None),
            self.addfriend(&john().to_string(), ""),
        ];
        assert_eq!(self.calls(), [Call::AcceptTp(lure(1))]);
        assert_eq!(self.grid.jobs.len(), 4);
        assert_eq!(self.commands.tasks.len(), 5);
        assert_eq!(self.waiting(), [] as [&str; 0]);
        self.told();
        answers
    }
}

#[test]
fn the_five_end_with_the_session_at_each_of_their_waits() {
    let mut rig = Rig::new();
    let answers = rig.the_five();
    rig.commands.session_lost();
    let lost = Response::Error("the session was lost".into());
    for answer in &answers {
        assert_eq!(answered_once(answer), lost);
    }
    let mut refused = take_refusals();
    refused.sort();
    assert_eq!(
        refused,
        [
            "control: accept refused: the session was lost",
            "control: accept refused: the session was lost",
            "control: addfriend refused: the session was lost",
            "control: decline refused: the session was lost",
            "control: tp refused: the session was lost",
        ]
    );
    // The requests went with the session.
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    assert!(rig.nothing_waits());
    assert!(rig.commands.jobs.is_empty());
    assert_eq!(rig.commands.next_deadline(), None);
    assert_eq!((rig.calls(), rig.told(), rig.commands.take_put_back()), (vec![], vec![], vec![]));
}

#[test]
fn the_five_end_with_the_simulator_at_each_of_their_waits() {
    let mut rig = Rig::new();
    let answers = rig.the_five();
    rig.commands.simulator_changed();
    // The teleport ends with its arrival, on the new simulator.
    rig.commands.arrived("Elsewhere");
    let [tp, rest @ ..] = &answers;
    assert_eq!(answered_once(tp), Response::Ok(Some("arrived in Elsewhere".into())));
    let changed = "the avatar changed simulator while the inventory was being read";
    for answer in rest {
        assert_eq!(answered_once(answer), Response::Error(changed.into()));
    }
    let mut refused = take_refusals();
    refused.sort();
    assert_eq!(
        refused,
        [
            format!("control: accept refused: {changed}"),
            format!("control: accept refused: {changed}"),
            format!("control: addfriend refused: {changed}"),
            format!("control: decline refused: {changed}"),
        ]
    );
    // The requests being answered wait again, under their numbers.
    assert_eq!(rig.numbers(), ["2", "3", "4"]);
    assert_eq!(rig.commands.take_arrivals(), []);
    assert!(rig.nothing_waits());
    assert!(rig.commands.jobs.is_empty());
    assert_eq!(rig.commands.next_deadline(), None);
    assert_eq!((rig.calls(), rig.told()), (vec![], vec![]));
}

#[test]
fn five_that_wait_for_the_inventory_answered_last_first_get_each_its_own_answer() {
    let mut rig = Rig::new();
    rig.gives(john(), "John Roe", false, false, 1);
    rig.gives(jane(), "Jane Doe", false, false, 2);
    rig.befriends(ann(), "Ann Poe", 0x41);
    rig.told();
    let befriends_folder = Uuid::from_bytes([0x73; 16]);
    let answers = [
        rig.accept("inventory", Some("John Roe")),
        rig.decline("inventory", Some("Jane Doe")),
        rig.accept("friend", None),
        rig.addfriend(&john().to_string(), ""),
        rig.inventory(&[]),
    ];
    let jobs = std::mem::take(&mut rig.grid.jobs);
    let asked: Vec<&What> = jobs.iter().map(|(_, _, what)| what).collect();
    assert_eq!(
        asked[..4],
        [
            &What::SystemFolder(inventory::ASSET_NOTECARD),
            &What::FolderOfType(inventory::FOLDER_TRASH),
            &What::FolderOfType(inventory::ASSET_CALLING_CARD),
            &What::FolderOfType(inventory::ASSET_CALLING_CARD),
        ]
    );
    assert!(matches!(asked[4], What::List { .. }), "{:?}", asked[4]);
    let found = [
        Outcome::Folder(notecards()),
        Outcome::Folder(trash()),
        Outcome::Folder(calling_cards()),
        Outcome::Folder(befriends_folder),
        Outcome::Listed(vec![entry(&radio(), "Objects/Radio")]),
    ];
    for ((id, _, _), found) in jobs.into_iter().zip(found).rev() {
        rig.answer(id, Ok(found));
    }
    assert_eq!(
        rig.calls(),
        [
            Call::OfferFriendship(john(), befriends_folder, FRIEND_TEXT.into()),
            Call::AnswerFriendship(ann(), transaction(0x41), calling_cards(), true),
            Call::DeclineInventory(jane(), false, transaction(2), trash()),
            Call::Trash(offered_item(2), false, trash()),
            Call::AcceptInventory(john(), false, transaction(1), notecards()),
        ]
    );
    let [accepted, declined, befriended, addfriend, listed] = &answers;
    assert_eq!(
        answered_once(accepted),
        Response::Ok(Some(format!("accepted notecard Rules from John Roe <{}>", john())))
    );
    assert_eq!(
        answered_once(declined),
        Response::Ok(Some(format!(
            "declined notecard Rules from Jane Doe <{}>, and moved it to the Trash",
            jane()
        )))
    );
    assert_eq!(
        answered_once(befriended),
        Response::Ok(Some(format!("accepted the friendship offer from Ann Poe <{}>", ann())))
    );
    assert_eq!(
        answered_once(addfriend),
        Response::Ok(Some(format!("offered {} friendship", john())))
    );
    let listing = format!("{}\tobject\tLeft Hand\t-\tObjects/Radio\t-", radio().id);
    assert_eq!(answered_once(listed), Response::Ok(Some(listing)));
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    assert!(rig.nothing_waits());
    assert_eq!(rig.commands.next_deadline(), None);
}

/// `accept anim` with these kinds to grant, as an action gives it.
fn accept_only(rig: &mut Rig, kind: &str, only: &[perms::Kind]) -> Receiver<Response> {
    rig.command(Request::Accept {
        kind: kind.to_string(),
        who: None,
        pay: None,
        only: Some(only.to_vec()),
    })
}

#[test]
fn an_accept_with_kinds_grants_those_of_the_request() {
    // Scenario "Part of a request granted" of "Accepting a request".
    const CAMERA: i32 = 0x400;
    let mut rig = Rig::new();
    take_refusals();
    rig.janes_asks(ball(), ANIM | CAMERA);
    rig.told();
    let answer = accept_only(&mut rig, "anim", &[perms::Kind::Anim]);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    let text = match answered_once(&answer) {
        Response::Ok(Some(text)) => text,
        other => panic!("{other:?}"),
    };
    assert!(text.ends_with(": trigger animations; not granted: track the camera"), "{text}");
    // Granted and forgotten.
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    // The mask of each kind: `anim` with both of its bits, `camera` too.
    for (asked, only, granted) in [
        (0x10 | 0x8000 | CONTROLS, perms::Kind::Anim, 0x10 | 0x8000),
        (0x400 | 0x800 | ANIM, perms::Kind::Camera, 0x400 | 0x800),
        (CONTROLS | ATTACH, perms::Kind::Controls, CONTROLS),
        (CONTROLS | ATTACH, perms::Kind::Attach, ATTACH),
    ] {
        rig.janes_asks(ball(), asked);
        rig.told();
        let answer = accept_only(&mut rig, only.name(), &[only]);
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), granted)], "{only}");
        assert!(matches!(answered_once(&answer), Response::Ok(Some(_))));
    }
    // A kind the request does not ask for is passed over.
    rig.janes_asks(ball(), ANIM);
    rig.told();
    let answer = accept_only(&mut rig, "anim", &[perms::Kind::Anim, perms::Kind::Camera]);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    assert!(matches!(answered_once(&answer), Response::Ok(Some(text)) if text.ends_with(": trigger animations")));
}

#[test]
fn an_accept_with_kinds_that_grants_nothing_is_refused() {
    // Scenario "None asked for" of "Nothing left to grant".
    let mut rig = Rig::new();
    take_refusals();
    rig.janes_asks(ball(), ANIM | CONTROLS);
    rig.told();
    let answer = accept_only(&mut rig, "anim", &[perms::Kind::Camera]);
    let reason = error(&answer);
    assert!(
        reason.contains("grants nothing of the request, which asks for `anim` and `controls`"),
        "{reason}"
    );
    assert_eq!(rig.calls(), []);
    // The request waits on, and the operator's `accept anim` grants it
    // whole.
    assert_eq!(rig.waiting().len(), 1);
    take_refusals();
    let answer = rig.accept("anim", None);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM | CONTROLS)]);
    assert!(matches!(answered_once(&answer), Response::Ok(Some(text)) if text.ends_with(": take controls, trigger animations")));
}
