//! `pay`, `prices` and `payees`: finding out whom a payment goes to, the
//! checks right before it is sent, and waiting for the grid to confirm it.
//! Which interface may use them is decided before they get here.
//!
//! Each command is a task of the runtime that reads from top to bottom.
//! What it waits for is a wait in one of the places `Money` keeps: the
//! payment under way, the handlers' payments that wait for their turn, the
//! `prices` and the `payees` that wait. `money_again` is what finds that
//! what a wait is for has come, however the bot came by it, and ends the
//! waits one at a time, in the order the commands are taken today; the
//! entry points that bring something call it.

use super::*;
use crate::control::PayTo;
use crate::events::SentBy;
use crate::payments::{limit_text, Decision, Interface, Ledger, Offer, Payee, PaymentsConfig};
use crate::txlog::{self, InFlight, Outcome, Transaction};
use russel_protocol::escape::escape;
use russel_protocol::udp::messages::{TransactionInfo, TRANSACTION_GIFT, TRANSACTION_PAY_OBJECT};
use std::collections::VecDeque;
use std::path::PathBuf;

/// How long the grid has to name an avatar a payment needs the name of.
pub const NAME_LIMIT: Duration = Duration::from_secs(5);
/// How long the simulator has to say what an object offers and whose it is.
pub const OFFER_LIMIT: Duration = Duration::from_secs(10);
/// How long a payment that was sent waits for the grid to confirm it.
pub const CONFIRM_LIMIT: Duration = Duration::from_secs(15);

/// Seconds since the Unix epoch by the system clock.
fn system_clock() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// What payments need to know, across sessions: the settings, the limit,
/// the balance, and the places where the payment commands wait.
pub struct Money {
    config: Option<PaymentsConfig>,
    ledger: Ledger,
    /// The newest balance the grid reported.
    balance: Option<i64>,
    /// The transactions file, while a row that counted against the limit
    /// waits to be written to it.
    unwritten: Option<PathBuf>,
    /// The wall clock, in seconds since the Unix epoch.
    clock: Box<dyn Fn() -> u64>,
    /// The one payment under way: a task's, from its first round trip to
    /// its answer, or the fee of a group.
    pay: Option<Place>,
    /// The turns of the handlers' `pay` commands that wait while another
    /// payment is under way, in the order they arrived.
    held: VecDeque<Turn>,
    /// The waits of the `prices` commands, by the order they were given.
    prices: BTreeMap<u64, Entry>,
    prices_given: u64,
    /// The `payees` commands that wait for names, in the order they were
    /// given.
    payees: Vec<PayeesEntry>,
    /// The avatars the grid said it does not know.
    not_avatars: HashSet<Uuid>,
    /// Transactions recorded here, for the message log to take, with
    /// whose command the payment was when it was one of the bot's.
    records: Vec<(Transaction, Option<SentBy>)>,
    /// The ids of the transactions the grid reported last, newest last.
    reported: VecDeque<Uuid>,
}

/// How many transaction ids are kept to tell a repeated report, as a
/// viewer keeps them.
const REPORTS_KEPT: usize = 30;

impl Default for Money {
    fn default() -> Money {
        Money {
            config: None,
            ledger: Ledger::new(None, None),
            balance: None,
            unwritten: None,
            clock: Box::new(system_clock),
            pay: None,
            held: VecDeque::new(),
            prices: BTreeMap::new(),
            prices_given: 0,
            payees: Vec::new(),
            not_avatars: HashSet::new(),
            records: Vec::new(),
            reported: VecDeque::new(),
        }
    }
}

/// Who an object's owner is, as the simulator said.
#[derive(Debug, Clone, Copy, PartialEq)]
enum OwnedBy {
    Avatar(Uuid),
    Group(Uuid),
}

/// What a payment or a `prices` command is about, as far as the command
/// has found out.
#[derive(Debug, Clone, PartialEq)]
enum Target {
    Avatar {
        /// The avatar as the command gave it.
        given: String,
        id: Option<Uuid>,
        /// Its login name, once known.
        name: Option<String>,
    },
    Object {
        object: Uuid,
        root: Option<Uuid>,
        offer: Option<Offer>,
        owner: Option<OwnedBy>,
        /// The name of the root prim, the linkset's.
        name: Option<String>,
        /// The owner's login name, once known.
        owner_name: Option<String>,
        /// The object scan has looked for it.
        looked: bool,
    },
    /// The fee for joining a group, which the grid takes when it gets the
    /// join or the acceptance.
    Group { group: Uuid, name: String, how: FeeFor },
}

impl Target {
    fn object(object: Uuid) -> Target {
        Target::Object {
            object,
            root: None,
            offer: None,
            owner: None,
            name: None,
            owner_name: None,
            looked: false,
        }
    }
}

/// What the avatar pays a group's fee for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FeeFor {
    /// `group join`.
    Join,
    /// `accept group`, of the invitation `id`.
    Accept { id: Uuid },
}

/// The transaction type of a fee for joining a group (`TRANS_GROUP_JOIN`).
pub const TRANSACTION_GROUP_JOIN: i32 = 1004;

/// What a payment's answer begins with when RLV held its description back.
pub const DESCRIPTION_BLOCKED: &str = "warning: Payment description is blocked by RLV";

/// A payment as `send_payment` takes it: the amount, the interface it came
/// through, whom it goes to and what goes with it. `amount` is `None` for
/// a `prices`, which pays nothing.
struct Payment {
    amount: Option<u32>,
    via: Interface,
    target: Target,
    /// The description to send with a payment to an avatar.
    description: Option<String>,
    /// RLV held the description back: the answer warns about it.
    held_back: bool,
}

/// The place of the payment under way.
enum Place {
    /// A payment of a task, from its first round trip to its answer: its
    /// amount, the words `under_way` names it by, and what it waits for,
    /// while it waits.
    Task { amount: u32, words: String, wait: Option<Entry> },
    /// The fee of a group, sent: no task waits for it, and the command
    /// that sent it is answered from the groups' own state.
    Fee(Fee),
}

/// The fee of a group that was sent.
struct Fee {
    payment: Payment,
    origin: Origin,
    in_flight: InFlight,
    deadline: Instant,
}

/// What a `pay` or a `prices` waits for, with what has come of it so far.
#[derive(Clone)]
enum Awaited {
    /// The avatar search `query` for the full name `full`, in lower case.
    Search { query: Uuid, full: String },
    /// The grid's word on the avatar `id`: its name, or that it is none.
    Avatar(Uuid),
    /// The simulator's description of `object`; `looked` once the object
    /// scan has looked for it to the end.
    Description { object: Uuid, looked: bool },
    /// What the root prim `root` of `object` offers, and whose it is and
    /// its name.
    Offer {
        object: Uuid,
        root: Uuid,
        offer: Option<Offer>,
        owner: Option<(OwnedBy, String)>,
    },
    /// The grid's word on the name of an object's owner; the command goes
    /// on without it once its time is up.
    OwnerName(Uuid),
    /// The grid's report on a payment that was sent.
    Report(InFlight),
}

/// A wait of a `pay` or a `prices`: what it waits for, until when, and
/// what ends it.
struct Entry {
    awaited: Awaited,
    deadline: Instant,
    end: rt::Sender<Ended>,
}

/// How the wait of a `pay` or a `prices` ended, with what it waited for
/// and what had come of it by then.
struct Ended {
    awaited: Awaited,
    how: How,
}

/// How a wait of a payment command ended.
enum How {
    /// What it waited for is there.
    Came,
    /// The search found nobody of that name.
    Nobody,
    /// The search failed, for this reason.
    Failed(String),
    /// Its time is up.
    Late,
    /// The avatar is not connected.
    Lost,
    /// The bot stops.
    Stopping,
    /// The grid reported the payment: its record, the balance and the
    /// reason the grid gave.
    Reported {
        tx: Transaction,
        balance: i32,
        description: String,
    },
}

/// The turn of a handler's `pay` that waits while another payment is
/// under way: its amount and the words `under_way` names it by. It ends
/// with `Came` when its turn comes, or `Lost`; it is dropped when the bot
/// stops.
struct Turn {
    amount: u32,
    words: String,
    end: rt::Sender<How>,
}

/// A `payees` waiting for the names of its UUID entries.
struct PayeesEntry {
    ids: Vec<Uuid>,
    deadline: Instant,
    end: rt::Sender<How>,
}

/// Where the waits of a `pay` or a `prices` go.
#[derive(Clone, Copy)]
enum Slot {
    /// The place of the payment under way.
    Payment,
    /// The table of `prices`, under its number.
    Prices(u64),
}

/// A `pay` or a `prices` as its task carries it from one round trip to
/// the next.
struct Command {
    origin: Origin,
    via: Interface,
    reply: Sender<Response>,
    slot: Slot,
    /// It has waited: a refusal names what it is about.
    waited: bool,
    /// It holds the place of the payment under way.
    holds: bool,
    payment: Payment,
}

impl Command {
    fn new(origin: Origin, via: Interface, reply: Sender<Response>, slot: Slot, amount: Option<u32>, target: Target) -> Command {
        Command {
            origin,
            via,
            reply,
            slot,
            waited: false,
            holds: false,
            payment: Payment {
                amount,
                via,
                target,
                description: None,
                held_back: false,
            },
        }
    }

    /// The command after a wait.
    fn waited(self) -> Command {
        Command { waited: true, ..self }
    }
}

/// How the first round trip of a payment to an object, or of a `prices`,
/// ended: the object is looked for, or asked about.
enum ObjectWait {
    Look(rt::Receiver<Ended>),
    Ask(rt::Receiver<Ended>),
}

/// One round trip of a `pay` or a `prices`: `step` with the commands, the
/// grid and the time. A refusal is answered and written to the operator
/// log within it, and ends the command: `None`.
async fn round<T: 'static>(
    cx: &rt::Cx<ForCommands>,
    mut command: Command,
    step: impl for<'g> FnOnce(&mut Commands, &mut Command, Option<&mut (dyn Grid + 'g)>, Instant) -> Result<T, String> + 'static,
) -> Option<(Command, T)> {
    cx.with(move |lent| {
        let grid = lent.grid.as_deref_mut();
        match step(lent.commands, &mut command, grid, lent.now) {
            Ok(value) => Some((command, value)),
            Err(reason) => {
                lent.commands.refuse_command(command, reason);
                None
            }
        }
    })
    .await
}

/// Waits for `wait` to end and takes in what came: the command after it,
/// or `None` where it was refused, or its wait went with the bot.
async fn after(cx: &rt::Cx<ForCommands>, command: Command, wait: rt::Receiver<Ended>) -> Option<Command> {
    let ended = wait.await?;
    let (command, ()) = round(cx, command.waited(), move |commands, command, _, _| commands.took(command, ended)).await?;
    Some(command)
}

/// `pay`: the amount, the description, the grid and the payment under way
/// or the handler's turn; whom it goes to; the checks and the payment;
/// the grid's word on it, and the answer.
pub(super) async fn pay(
    cx: rt::Cx<ForCommands>,
    origin: Origin,
    via: Interface,
    (amount, payee, description): (u32, PayTo, Option<String>),
    reply: Sender<Response>,
) {
    let target = match payee {
        PayTo::Avatar(given) => Target::Avatar {
            given: given.trim().to_string(),
            id: None,
            name: None,
        },
        PayTo::Object(object) => Target::object(object),
    };
    let command = Command::new(origin, via, reply, Slot::Payment, Some(amount), target);
    let _ = paying(&cx, command, description).await;
}

async fn paying(cx: &rt::Cx<ForCommands>, command: Command, description: Option<String>) -> Option<()> {
    let (mut command, turn) = round(cx, command, move |commands, command, grid, _| {
        commands.begin_pay(command, description, grid)
    })
    .await?;
    // A handler's payment waits its turn while another is under way.
    if let Some(turn) = turn {
        let how = turn.await?;
        command = round(cx, command.waited(), move |commands, command, grid, _| {
            commands.take_turn(command, how, grid)
        })
        .await?
        .0;
    }
    let command = match command.payment.target {
        Target::Avatar { .. } => avatar(cx, command).await?,
        _ => object(cx, command).await?,
    };
    let (command, report) = round(cx, command, |commands, command, grid, now| commands.send(command, grid, now)).await?;
    let ended = report.await?;
    cx.with(move |lent| lent.commands.paid(command.waited(), ended)).await;
    Some(())
}

/// Whom a payment to an avatar goes to: the search for a name the bot
/// does not know, then the grid's word on whether it is an avatar.
async fn avatar(cx: &rt::Cx<ForCommands>, command: Command) -> Option<Command> {
    let (mut command, search) = round(cx, command, |commands, command, grid, now| {
        commands.search_payee(command, grid, now)
    })
    .await?;
    if let Some(search) = search {
        command = after(cx, command, search).await?;
    }
    let (mut command, naming) = round(cx, command, |commands, command, grid, now| commands.name(command, grid, now)).await?;
    if let Some(naming) = naming {
        command = after(cx, command, naming).await?;
    }
    Some(command)
}

/// What an object is that a payment or a `prices` is about: described, or
/// looked for first; what it offers and whose it is; its owner's name.
async fn object(cx: &rt::Cx<ForCommands>, command: Command) -> Option<Command> {
    let (mut command, mut wait) = round(cx, command, |commands, command, grid, now| commands.ask_object(command, grid, now)).await?;
    while let ObjectWait::Look(look) = wait {
        command = after(cx, command, look).await?;
        (command, wait) = round(cx, command, |commands, command, grid, now| commands.ask_object(command, grid, now)).await?;
    }
    let ObjectWait::Ask(asked) = wait else { return None };
    let mut command = after(cx, command, asked).await?;
    let (next, naming) = round(cx, command, |commands, command, _, now| commands.name_owner(command, now)).await?;
    command = next;
    if let Some(naming) = naming {
        command = after(cx, command, naming).await?;
    }
    Some(command)
}

/// `prices`: the object, as a payment to it finds it out; then the
/// answer.
pub(super) async fn prices(cx: rt::Cx<ForCommands>, origin: Origin, via: Interface, object: String, reply: Sender<Response>) {
    let command = Command::new(origin, via, reply, Slot::Prices(0), None, Target::object(Uuid::nil()));
    let _ = pricing(&cx, command, object).await;
}

async fn pricing(cx: &rt::Cx<ForCommands>, command: Command, object: String) -> Option<()> {
    let (command, ()) = round(cx, command, move |commands, command, grid, _| {
        commands.begin_prices(command, &object, grid)
    })
    .await?;
    let command = self::object(cx, command).await?;
    cx.with(move |lent| lent.commands.answer_prices(command)).await;
    Some(())
}

/// `payees`: the names of the UUID entries asked for; the listing at once
/// when none is missing, or once they are in or their time is up.
pub(super) async fn payees(cx: rt::Cx<ForCommands>, origin: Origin, via: Interface, reply: Sender<Response>) {
    let quiet = origin.quiet();
    let refuse = move |commands: &mut Commands, reply: Sender<Response>, reason: String| {
        if !quiet {
            commands.tell(format!("{via}: payees refused: {reason}"));
        }
        let _ = reply.send(Response::Error(reason));
    };
    let answer = reply.clone();
    let asked = cx
        .with(move |lent| match lent.commands.ask_payees(lent.grid.as_deref_mut(), lent.now) {
            Ok(wait) => Some(wait),
            Err(reason) => {
                refuse(lent.commands, answer, reason);
                None
            }
        })
        .await;
    let Some(wait) = asked else { return };
    if let Some(wait) = wait {
        match wait.await {
            Some(How::Came) => {}
            Some(_) => return cx.with(move |lent| refuse(lent.commands, reply, NOT_CONNECTED.to_string())).await,
            None => return,
        }
    }
    cx.with(move |lent| lent.commands.list_payees(origin, via, reply)).await;
}

/// `Jane Doe` for the key `jane doe` of a name entry.
fn login_name(key: &str) -> String {
    key.split(' ')
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Commands {
    // ------------------------------------------------------------ settings

    /// The `[payments]` table, and the limit as the transactions file left
    /// it.
    pub fn set_payments(&mut self, config: Option<PaymentsConfig>, ledger: Ledger) {
        self.money.config = config;
        self.money.ledger = ledger;
    }

    /// Sets the wall clock payments are counted by.
    #[cfg(test)]
    pub fn set_clock(&mut self, clock: impl Fn() -> u64 + 'static) {
        self.money.clock = Box::new(clock);
    }

    /// The wall clock payments are counted by, in seconds since the Unix
    /// epoch.
    pub(super) fn wall(&self) -> u64 {
        (self.money.clock)()
    }

    pub fn balance(&self) -> Option<i64> {
        self.money.balance
    }

    /// The value of the `limit` line of `status`.
    pub fn limit_text(&self) -> String {
        limit_text(&self.money.ledger, (self.money.clock)())
    }

    /// Whether a row that counted against the limit waits to be written,
    /// and to which file.
    pub fn set_unwritten(&mut self, file: Option<PathBuf>) {
        self.money.unwritten = file;
    }

    /// The transactions recorded here since this was last asked, each
    /// with whose command the payment was: none but for a payment or a
    /// fee of the bot's that this record settles.
    pub fn take_transactions(&mut self) -> Vec<(Transaction, Option<SentBy>)> {
        std::mem::take(&mut self.money.records)
    }

    /// The records alone, for the tests that look at nothing else.
    #[cfg(test)]
    pub fn take_records(&mut self) -> Vec<Transaction> {
        self.take_transactions().into_iter().map(|(tx, _)| tx).collect()
    }

    /// Records a transaction of a payment or a fee of `origin`'s.
    fn record_ours(&mut self, origin: Origin, tx: Transaction) {
        self.money.records.push((tx, Some(origin.sent_by())));
    }

    /// Why a payment or a fee cannot start now, if one is under way or a
    /// handler's waits.
    fn under_way(&self) -> Option<String> {
        let (amount, words) = match &self.money.pay {
            Some(Place::Task { amount, words, .. }) => (*amount, words.clone()),
            Some(Place::Fee(fee)) => (fee.payment.amount.unwrap_or(0), self.target_words(&fee.payment.target)),
            None => {
                let turn = self.money.held.front()?;
                (turn.amount, turn.words.clone())
            }
        };
        Some(format!("a payment is under way: L${amount} to {words}; wait for its answer"))
    }

    // ------------------------------------------------------------ commands

    /// Carries out `pay`, `prices` or `payees` for an interface that may
    /// use them: begins its task and drives it with `grid`.
    pub fn money_command<G: Grid>(
        &mut self,
        origin: Origin,
        via: Interface,
        request: Request,
        reply: Sender<Response>,
        grid: Option<&mut G>,
        now: Instant,
    ) {
        let cx = self.mailbox.cx();
        match request {
            Request::Pay {
                amount,
                payee,
                description,
            } => self.begin_task(pay(cx, origin, via, (amount, payee, description), reply)),
            Request::Prices(object) => self.begin_task(prices(cx, origin, via, object, reply)),
            Request::Payees => self.begin_task(payees(cx, origin, via, reply)),
            request => {
                let reason = "not a payment command".to_string();
                if !origin.quiet() {
                    self.tell(format!("{via}: {} refused: {reason}", request.name()));
                }
                let _ = reply.send(Response::Error(reason));
                return;
            }
        };
        self.run(grid, now);
    }

    /// Answers a `pay` or a `prices` with its refusal, and writes it to
    /// the operator log: as the command was given while it has not waited,
    /// with what it is about once it has. A quiet origin's is not written.
    fn refuse_command(&mut self, command: Command, reason: String) {
        if command.holds {
            self.money.pay = None;
        }
        if !command.origin.quiet() {
            let what = match (command.waited, command.payment.amount) {
                (false, Some(_)) => "pay".to_string(),
                (false, None) => "prices".to_string(),
                (true, Some(amount)) => format!("pay L${amount} to {}", self.target_words(&command.payment.target)),
                (true, None) => format!("prices of {}", self.target_words(&command.payment.target)),
            };
            self.tell(format!("{}: {what} refused: {reason}", command.via));
        }
        let _ = command.reply.send(Response::Error(reason));
    }

    /// The first round trip of a `pay`: the amount, the description, the
    /// grid; a handler's payment waits its turn while another is under
    /// way, the operator learns at once that one is. Otherwise the payment
    /// takes the place.
    fn begin_pay(
        &mut self,
        command: &mut Command,
        description: Option<String>,
        grid: Option<&mut (dyn Grid + '_)>,
    ) -> Result<Option<rt::Receiver<How>>, String> {
        let amount = command.payment.amount.unwrap_or(0);
        // A handler's amount is a value, which may be 0; the operator's
        // was read as the command was.
        crate::control::parse_amount(&amount.to_string())?;
        // So is a handler's description: one line of at most 127 bytes.
        command.payment.description = description.map(|text| crate::control::check_description(&text)).transpose()?;
        let grid = grid.ok_or(NOT_CONNECTED)?;
        grid.present()?;
        let held = matches!(command.origin, Origin::Handler(_)) && (self.money.pay.is_some() || !self.money.held.is_empty());
        if held {
            let (end, wait) = rt::oneshot();
            let words = self.target_words(&command.payment.target);
            self.money.held.push_back(Turn { amount, words, end });
            return Ok(Some(wait));
        }
        if let Some(reason) = self.under_way() {
            return Err(reason);
        }
        self.take_place(command);
        Ok(None)
    }

    /// A handler's payment whose turn has come: checked as one that
    /// arrives now, and under way.
    fn take_turn(&mut self, command: &mut Command, how: How, grid: Option<&mut (dyn Grid + '_)>) -> Result<(), String> {
        if !matches!(how, How::Came) {
            return Err(NOT_CONNECTED.to_string());
        }
        grid.ok_or(NOT_CONNECTED)?.present()?;
        self.take_place(command);
        Ok(())
    }

    fn take_place(&mut self, command: &mut Command) {
        self.money.pay = Some(Place::Task {
            amount: command.payment.amount.unwrap_or(0),
            words: self.target_words(&command.payment.target),
            wait: None,
        });
        command.holds = true;
    }

    /// Puts the wait of `command` for `awaited` where it goes.
    fn wait_for(&mut self, command: &Command, awaited: Awaited, deadline: Instant) -> rt::Receiver<Ended> {
        let (end, wait) = rt::oneshot();
        let entry = Entry { awaited, deadline, end };
        match command.slot {
            Slot::Payment => {
                let shown = self.target_words(&command.payment.target);
                if let Some(Place::Task { words, wait, .. }) = &mut self.money.pay {
                    *words = shown;
                    *wait = Some(entry);
                }
            }
            Slot::Prices(number) => {
                self.money.prices.insert(number, entry);
            }
        }
        wait
    }

    /// The first round trip of a `prices`: the object's UUID and the grid.
    fn begin_prices(&mut self, command: &mut Command, object: &str, grid: Option<&mut (dyn Grid + '_)>) -> Result<(), String> {
        let object = Uuid::parse_str(object.trim())
            .map_err(|_| format!("`prices` takes an object's UUID, not \"{object}\"; `scan --pay` lists what takes money"))?;
        let grid = grid.ok_or(NOT_CONNECTED)?;
        grid.present()?;
        self.money.prices_given += 1;
        command.slot = Slot::Prices(self.money.prices_given);
        command.payment.target = Target::object(object);
        Ok(())
    }

    /// The search for the payee's name, where the bot does not know it.
    fn search_payee(
        &mut self,
        command: &mut Command,
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<Option<rt::Receiver<Ended>>, String> {
        let Target::Avatar { given, id, name } = &mut command.payment.target else {
            return Ok(None);
        };
        let full = match parse_recipient(given)? {
            Recipient::Id(uuid) => {
                *id = Some(uuid);
                return Ok(None);
            }
            Recipient::Name(full) => full,
        };
        if let Some((uuid, proper)) = self.known.get(&full).cloned() {
            *id = Some(uuid);
            *name = Some(proper);
            return Ok(None);
        }
        self.queries += 1;
        let query = Uuid::from_u128(self.queries);
        grid.ok_or(NOT_CONNECTED)?.find_avatar(query, search_text(&full), now)?;
        Ok(Some(self.wait_for(command, Awaited::Search { query, full }, now + LOOKUP_LIMIT)))
    }

    /// The payee is no avatar of the bot's own, and the grid knows it as
    /// an avatar: by its name, or asked.
    fn name(
        &mut self,
        command: &mut Command,
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<Option<rt::Receiver<Ended>>, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let Target::Avatar { id: Some(uuid), name, .. } = &mut command.payment.target else {
            return Ok(None);
        };
        let uuid = *uuid;
        if uuid == grid.own_id() {
            return Err("the avatar cannot pay itself".to_string());
        }
        if name.is_some() {
            return Ok(None);
        }
        match self.name_state(uuid) {
            NameState::Known(known) => {
                *name = Some(known);
                Ok(None)
            }
            NameState::NoAvatar => Err(no_avatar(uuid)),
            NameState::Failed | NameState::Waiting => {
                self.ask_name(uuid);
                Ok(Some(self.wait_for(command, Awaited::Avatar(uuid), now + NAME_LIMIT)))
            }
        }
    }

    /// The object described, or looked for first; then what it offers and
    /// whose it is asked.
    fn ask_object(&mut self, command: &mut Command, grid: Option<&mut (dyn Grid + '_)>, now: Instant) -> Result<ObjectWait, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let Target::Object { object, looked, .. } = &mut command.payment.target else {
            return Err("not an object".to_string());
        };
        let object = *object;
        let root = loop {
            match grid.money_target(object) {
                Some((_, false)) => return Err(format!("the object {object} does not take money")),
                Some((found, true)) => break found,
                None if *looked => return Err(grid.unknown_object(object)),
                None => match grid.look_for(object, now)? {
                    Look::Waiting => {
                        // The scan gives up by itself; this is for one that does not.
                        let deadline = now + OFFER_LIMIT + Duration::from_secs(1);
                        let awaited = Awaited::Description { object, looked: false };
                        return Ok(ObjectWait::Look(self.wait_for(command, awaited, deadline)));
                    }
                    Look::Known | Look::GaveUp => *looked = true,
                },
            }
        };
        if let Target::Object { root: slot, .. } = &mut command.payment.target {
            *slot = Some(root);
        }
        grid.request_pay_price(root, now)?;
        grid.object_owner(root, now)?;
        let awaited = Awaited::Offer {
            object,
            root,
            offer: None,
            owner: None,
        };
        Ok(ObjectWait::Ask(self.wait_for(command, awaited, now + OFFER_LIMIT)))
    }

    /// The name of an object's owner, where the grid has it or can be
    /// asked; without it, as far as the lists let it go.
    fn name_owner(&mut self, command: &mut Command, now: Instant) -> Result<Option<rt::Receiver<Ended>>, String> {
        let Target::Object {
            owner: Some(OwnedBy::Avatar(owner)),
            owner_name: owner_name @ None,
            ..
        } = &mut command.payment.target
        else {
            return Ok(None);
        };
        let owner = *owner;
        match self.name_state(owner) {
            NameState::Known(known) => {
                *owner_name = Some(known);
                Ok(None)
            }
            NameState::Waiting | NameState::Failed => {
                self.ask_name(owner);
                Ok(Some(self.wait_for(command, Awaited::OwnerName(owner), now + NAME_LIMIT)))
            }
            NameState::NoAvatar => Ok(None),
        }
    }

    /// Takes in how a wait of `command` ended: what came goes into what
    /// it has gathered; an end that is no answer refuses it.
    fn took(&mut self, command: &mut Command, ended: Ended) -> Result<(), String> {
        let target = &mut command.payment.target;
        match (&ended.awaited, &mut *target) {
            (Awaited::Description { looked, .. }, Target::Object { looked: slot, .. }) => *slot |= *looked,
            (
                Awaited::Offer { offer, owner, .. },
                Target::Object {
                    offer: offer_slot,
                    owner: owner_slot,
                    name,
                    ..
                },
            ) => {
                if offer.is_some() {
                    *offer_slot = offer.clone();
                }
                if let Some((by, named)) = owner {
                    *owner_slot = Some(*by);
                    *name = Some(named.clone());
                }
            }
            _ => {}
        }
        let given = match target {
            Target::Avatar { given, .. } => given.clone(),
            _ => String::new(),
        };
        match ended.how {
            How::Came => self.came(command, &ended.awaited),
            How::Nobody => Err(format!("the grid knows no avatar named \"{given}\"")),
            How::Failed(reason) => Err(format!("the lookup of \"{given}\" failed: {reason}")),
            How::Late => Err(too_late(&command.payment.target, &ended.awaited)),
            How::Lost => Err(NOT_CONNECTED.to_string()),
            How::Stopping => Err("the bot is stopping".to_string()),
            How::Reported { .. } => Ok(()),
        }
    }

    /// What came for a wait that ended with it.
    fn came(&mut self, command: &mut Command, awaited: &Awaited) -> Result<(), String> {
        match (awaited, &mut command.payment.target) {
            (Awaited::Search { full, .. }, Target::Avatar { given, id, name }) => match self.known.get(full) {
                Some((uuid, proper)) => {
                    *id = Some(*uuid);
                    *name = Some(proper.clone());
                    Ok(())
                }
                None => Err(format!("the grid knows no avatar named \"{given}\"")),
            },
            (Awaited::Avatar(uuid), Target::Avatar { name, .. }) => match self.name_state(*uuid) {
                NameState::Known(known) => {
                    *name = Some(known);
                    Ok(())
                }
                NameState::NoAvatar => Err(no_avatar(*uuid)),
                NameState::Failed | NameState::Waiting => Err(format!("the grid could not say whether {uuid} is an avatar; try again")),
            },
            (Awaited::OwnerName(owner), Target::Object { owner_name, .. }) => {
                if let NameState::Known(known) = self.name_state(*owner) {
                    *owner_name = Some(known);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// The checks right before a payment is sent, the payment, and the
    /// wait for the grid's report.
    fn send(&mut self, command: &mut Command, grid: Option<&mut (dyn Grid + '_)>, now: Instant) -> Result<rt::Receiver<Ended>, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let in_flight = self.send_payment(&mut command.payment, grid, now)?;
        Ok(self.wait_for(command, Awaited::Report(in_flight), now + CONFIRM_LIMIT))
    }

    /// The answer to a payment the grid reported, or did not: answered,
    /// written to the operator log and recorded, and the place is left.
    fn paid(&mut self, command: Command, ended: Ended) {
        let Awaited::Report(in_flight) = &ended.awaited else { return };
        self.money.pay = None;
        let payment = &command.payment;
        let shown = self.target_words(&payment.target);
        let amount = payment.amount.unwrap_or(0);
        let via = command.via;
        let why = match ended.how {
            How::Reported { tx, balance, description } => {
                match tx.kind {
                    txlog::Kind::Paid => {
                        self.tell(format!("{via}: pay L${amount} to {shown}: made, balance L${balance}"));
                        let answer = format!("paid L${amount} to {shown}; the balance is L${balance}");
                        let _ = command.reply.send(Response::Ok(Some(warned(payment, answer))));
                    }
                    _ => {
                        if in_flight.counted > 0 {
                            self.money.ledger.release(in_flight.counted);
                        }
                        let reason = match description.trim() {
                            "" => "the grid gave no reason".to_string(),
                            reason => reason.to_string(),
                        };
                        self.tell(format!("{via}: pay L${amount} to {shown}: failed: {reason}"));
                        let answer = format!("the grid refused the payment of L${amount} to {shown}: {reason}");
                        let _ = command.reply.send(Response::Error(warned(payment, answer)));
                    }
                }
                return self.record_ours(command.origin, tx);
            }
            How::Late => format!("the grid has not confirmed it within {} s", CONFIRM_LIMIT.as_secs()),
            How::Lost => "the session was lost before the grid confirmed it".to_string(),
            How::Stopping => "the bot stopped before the grid confirmed it".to_string(),
            _ => return,
        };
        self.tell(format!("{via}: pay L${amount} to {shown}: not confirmed: {why}"));
        let answer = format!(
            "the payment of L${amount} to {shown} was sent, but {why}; it counts as paid. \
             Check the balance with `status` before paying again"
        );
        let _ = command.reply.send(Response::Error(warned(payment, answer)));
        let wall = (self.money.clock)();
        let tx = in_flight.unconfirmed(wall);
        self.record_ours(command.origin, tx);
    }

    /// The answer to a `prices`.
    fn answer_prices(&mut self, command: Command) {
        let answer = self.prices_answer(&command.payment.target);
        if !command.origin.quiet() {
            let shown = self.target_words(&command.payment.target);
            self.tell(format!("{}: prices of {shown}", command.via));
        }
        let _ = command.reply.send(Response::Ok(Some(answer)));
    }

    /// The first round trip of a `payees`: the grid, and the names of the
    /// UUID entries asked for. The wait for them, when one is missing.
    fn ask_payees(&mut self, grid: Option<&mut (dyn Grid + '_)>, now: Instant) -> Result<Option<rt::Receiver<How>>, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        grid.present()?;
        let ids: Vec<Uuid> = self
            .payee_entries()
            .into_iter()
            .filter_map(|(entry, _)| match entry {
                perms::Entry::Id(id) => Some(id),
                perms::Entry::Name { .. } => None,
            })
            .collect();
        for id in &ids {
            self.ask_name(*id);
        }
        if !ids.iter().any(|id| self.name_state(*id) == NameState::Waiting) {
            return Ok(None);
        }
        let (end, wait) = rt::oneshot();
        self.money.payees.push(PayeesEntry {
            ids,
            deadline: now + NAME_LIMIT,
            end,
        });
        Ok(Some(wait))
    }

    /// The answer to a `payees`, with the names that are in.
    fn list_payees(&mut self, origin: Origin, via: Interface, reply: Sender<Response>) {
        let mut lines = Vec::new();
        for (entry, lists) in &self.payee_entries() {
            match entry {
                perms::Entry::Name { key, .. } => lines.push(format!("?\t{}\t{lists}", login_name(key))),
                perms::Entry::Id(id) => {
                    if let NameState::Known(name) = self.name_state(*id) {
                        lines.push(format!("{id}\t{}\t{lists}", escape(&name)));
                    }
                }
            }
        }
        if !origin.quiet() {
            self.tell(format!("{via}: payees: listed {}", lines.len()));
        }
        let text = (!lines.is_empty()).then(|| lines.join("\n"));
        let _ = reply.send(Response::Ok(text));
    }

    /// The entries of the whitelist and the unlimited list, each once, with
    /// the lists it is on.
    fn payee_entries(&self) -> Vec<(perms::Entry, &'static str)> {
        let Some(config) = &self.money.config else {
            return Vec::new();
        };
        let white = config.whitelist.as_deref().unwrap_or(&[]);
        let mut entries: Vec<(perms::Entry, &'static str)> = Vec::new();
        for entry in white {
            if !entries.iter().any(|(e, _)| e == entry) {
                let lists = match config.unlimited.contains(entry) {
                    true => "whitelist,unlimited",
                    false => "whitelist",
                };
                entries.push((entry.clone(), lists));
            }
        }
        for entry in &config.unlimited {
            if !entries.iter().any(|(e, _)| e == entry) {
                entries.push((entry.clone(), "unlimited"));
            }
        }
        entries
    }

    // ------------------------------------------------------------- names

    /// Asks the grid for the login name of `id`, unless it is known, or
    /// known to be no avatar's, or asked for already. A lookup that came
    /// to nothing before is tried again.
    fn ask_name(&mut self, id: Uuid) {
        if matches!(self.name_state(id), NameState::Known(_) | NameState::NoAvatar) {
            return;
        }
        if self.owner_lookups.insert(id) {
            self.owners.remove(&id);
            self.wanted_names.push(id);
        }
    }

    fn name_state(&self, id: Uuid) -> NameState {
        match self.owners.get(&id) {
            Some(Some(names)) => NameState::Known(names.legacy.clone()),
            _ if self.money.not_avatars.contains(&id) => NameState::NoAvatar,
            Some(None) if !self.owner_lookups.contains(&id) => NameState::Failed,
            _ => NameState::Waiting,
        }
    }

    /// The grid does not know these as avatars.
    pub(super) fn not_avatars(&mut self, missing: &[Uuid]) {
        self.money.not_avatars.extend(missing);
    }

    // ------------------------------------------------------------- words

    /// The answer to `prices`.
    fn prices_answer(&self, target: &Target) -> String {
        let Target::Object {
            offer: Some(offer),
            owner: Some(owner),
            name,
            owner_name,
            ..
        } = target
        else {
            return String::new();
        };
        let owner = match (owner, owner_name) {
            (OwnedBy::Group(group), _) => format!("group {group}"),
            (OwnedBy::Avatar(_), Some(name)) => escape(name),
            (OwnedBy::Avatar(id), None) => id.to_string(),
        };
        format!(
            "object: {}\nowner: {owner}\nprices: {}\nother amounts: {}",
            escape(name.as_deref().unwrap_or_default()),
            offer.prices_text(),
            offer.other_text()
        )
    }

    /// The payee as the log and the answers name it.
    fn target_words(&self, target: &Target) -> String {
        match target {
            Target::Avatar { given, id: None, .. } => format!("\"{given}\""),
            Target::Avatar { id: Some(id), name, .. } => whom(*id, name.as_deref().unwrap_or_default()),
            Target::Object {
                object,
                name,
                owner,
                owner_name,
                ..
            } => object_words(*object, name.as_deref(), *owner, owner_name.as_deref()),
            Target::Group { group, name, .. } => format!("the group \"{name}\" <{group}>"),
        }
    }

    // ------------------------------------------------------------- sending

    /// The checks right before a payment is sent, and the sending: the
    /// object's amounts, the lists, the balance, the record of the limit
    /// and the limit itself. Gives what was sent, for the grid's report
    /// to be matched with.
    fn send_payment<G: Grid + ?Sized>(&mut self, payment: &mut Payment, grid: &mut G, now: Instant) -> Result<InFlight, String> {
        let amount = payment.amount.expect("a payment");
        let config = self
            .money
            .config
            .clone()
            .ok_or("payments are not enabled: the config has no `[payments]` table")?;
        let shown = self.target_words(&payment.target);
        let (payee, in_flight, dest, kind, description) = match &payment.target {
            Target::Avatar { id, name, .. } => {
                let id = id.expect("resolved");
                let payee = Payee {
                    avatar: Some((id, name.clone())),
                    object: None,
                };
                let flight = InFlight {
                    amount,
                    counted: 0,
                    code: TRANSACTION_GIFT,
                    party: Some(id),
                    party_group: false,
                    avatar_name: name.clone().unwrap_or_default(),
                    object_name: String::new(),
                    object: None,
                    description: String::new(),
                    fallback: String::new(),
                };
                // The description is a message to the payee: RLV holds it
                // back as it would an instant message.
                let description = match payment.description.clone() {
                    Some(text) => {
                        let talking = self.talking.contains(&id);
                        match Origin::Operator.limits(grid.restrictions()).im(id, talking) {
                            Ok(()) => text,
                            Err(_) => {
                                payment.held_back = true;
                                String::new()
                            }
                        }
                    }
                    None => String::new(),
                };
                let flight = InFlight {
                    description: description.clone(),
                    ..flight
                };
                (payee, flight, id, TRANSACTION_GIFT, description)
            }
            Target::Object {
                object,
                offer,
                owner,
                name,
                owner_name,
                ..
            } => {
                let offer = offer.as_ref().expect("asked");
                if !offer.allows(amount) {
                    let other = match offer.other {
                        crate::payments::Other::No => "no other amount",
                        _ => "other amounts",
                    };
                    let quick = match offer.quick.is_empty() {
                        true => "no quick-pay amount".to_string(),
                        false => offer.quick.iter().map(|n| format!("L${n}")).collect::<Vec<_>>().join(", "),
                    };
                    return Err(format!("{shown} does not take L${amount}: it offers {quick} and {other}"));
                }
                let (party, group) = match owner.expect("asked") {
                    OwnedBy::Avatar(id) => (Some(id), false),
                    OwnedBy::Group(group) => (Some(group), true),
                };
                let payee = Payee {
                    avatar: (!group).then(|| (party.expect("an owner"), owner_name.clone())),
                    object: Some(*object),
                };
                let flight = InFlight {
                    amount,
                    counted: 0,
                    code: TRANSACTION_PAY_OBJECT,
                    party,
                    party_group: group,
                    avatar_name: owner_name.clone().unwrap_or_default(),
                    object_name: name.clone().unwrap_or_default(),
                    object: Some(*object),
                    description: String::new(),
                    fallback: String::new(),
                };
                let description = name.clone().unwrap_or_default();
                (payee, flight, *object, TRANSACTION_PAY_OBJECT, description)
            }
            Target::Group { group, name, .. } => {
                // Only the group's UUID matches an entry of the lists.
                let payee = Payee {
                    avatar: None,
                    object: Some(*group),
                };
                let flight = InFlight {
                    amount,
                    code: TRANSACTION_GROUP_JOIN,
                    party: Some(*group),
                    party_group: true,
                    fallback: format!("Fee to join {name}"),
                    ..InFlight::default()
                };
                (payee, flight, *group, TRANSACTION_GROUP_JOIN, String::new())
            }
        };
        let named = payee.avatar.as_ref().is_none_or(|(_, name)| name.is_some());
        if config.needs_name() && !named {
            return Err(format!(
                "the lists of `[payments]` could not be checked: the grid did not name {shown} within {} s",
                NAME_LIMIT.as_secs()
            ));
        }
        let counts = match config.decide(&payee) {
            Decision::Refused(refusal) => return Err(format!("{shown} {}", refusal.words())),
            Decision::Unlimited => false,
            Decision::Counted => true,
        };
        if let Some(balance) = self.money.balance {
            if i64::from(amount) > balance {
                return Err(format!("the avatar has L${balance}, less than L${amount}"));
            }
        }
        let wall = (self.money.clock)();
        let limited = counts && config.limit.is_some();
        if limited {
            if let Some(file) = &self.money.unwritten {
                return Err(format!(
                    "an earlier payment could not be written to {}, which keeps the limit; \
                     no payment that counts is made until it is",
                    file.display()
                ));
            }
        }
        if counts {
            self.money.ledger.reserve(amount, wall).map_err(|left| {
                let renews = match self.money.ledger.renews_at(wall) {
                    Some(at) => format!("; the limit renews on {}", russel_protocol::log::format_timestamp(at)),
                    None => String::new(),
                };
                format!("L${amount} is more than what is left of the limit: L${left}{renews}")
            })?;
        }
        let in_flight = InFlight {
            counted: if counts { amount } else { 0 },
            ..in_flight
        };
        let sent = match &payment.target {
            // The grid takes the fee itself: the bot sends the join or the
            // acceptance and no payment of its own.
            Target::Group { group, how, .. } => match how {
                FeeFor::Join => grid.join_group(*group, now),
                FeeFor::Accept { id } => grid.answer_invitation(*group, *id, true, now),
            },
            _ => grid.pay(dest, amount as i32, kind, &description, now),
        };
        if let Err(e) = sent {
            if counts {
                self.money.ledger.release(amount);
            }
            return Err(e);
        }
        let counted = match counts {
            true => format!(", counted against the limit (left: {})", limit_text(&self.money.ledger, wall)),
            false => ", not counted against the limit".to_string(),
        };
        let described = match (&payment.description, payment.held_back) {
            (Some(_), true) => ", without its description, which RLV holds back".to_string(),
            (Some(text), false) => format!(", with the description \"{}\"", escape(text)),
            (None, _) => String::new(),
        };
        let verb = match payment.target {
            Target::Group { how: FeeFor::Join, .. } => "join, paying",
            Target::Group { .. } => "accept the invitation, paying",
            _ => "pay",
        };
        self.tell(format!("{}: {verb} L${amount} to {shown}: sent{described}{counted}", payment.via));
        Ok(in_flight)
    }

    // -------------------------------------------- what ends the waits

    /// Whether what `awaited` waits for is there now.
    fn wait_over<G: Grid + ?Sized>(&self, awaited: &Awaited, deadline: Instant, grid: &G, now: Instant) -> bool {
        match awaited {
            Awaited::Search { full, .. } => self.known.contains_key(full),
            Awaited::Avatar(id) => self.name_state(*id) != NameState::Waiting,
            Awaited::Description { object, looked } => *looked || grid.money_target(*object).is_some(),
            Awaited::Offer { offer, owner, .. } => offer.is_some() && owner.is_some(),
            Awaited::OwnerName(id) => self.name_state(*id) != NameState::Waiting || now >= deadline,
            Awaited::Report(_) => false,
        }
    }

    /// Goes on with the commands whose waits are over: the payment, then
    /// each `prices` in the order they were given, each driven with `grid`
    /// before the next; then the handlers' payments that waited, one at a
    /// time while none is under way; then the `payees`. Without a grid,
    /// every wait but that of a payment sent ends as not connected.
    pub(super) fn money_again<G: Grid>(&mut self, mut grid: Option<&mut G>, now: Instant) {
        let over = match &self.money.pay {
            Some(Place::Task { wait: Some(entry), .. }) => match grid.as_deref() {
                None => !matches!(entry.awaited, Awaited::Report(_)),
                Some(grid) => self.wait_over(&entry.awaited, entry.deadline, grid, now),
            },
            _ => false,
        };
        let pay = match (over, &mut self.money.pay) {
            (true, Some(Place::Task { wait, .. })) => wait.take(),
            _ => None,
        };
        if let Some(entry) = pay {
            self.end_again(entry, grid.is_some());
            self.run(grid.as_deref_mut(), now);
        }
        let numbers: Vec<u64> = self.money.prices.keys().copied().collect();
        for number in numbers {
            let Some(entry) = self.money.prices.get(&number) else { continue };
            let over = match grid.as_deref() {
                None => true,
                Some(grid) => self.wait_over(&entry.awaited, entry.deadline, grid, now),
            };
            if over {
                let entry = self.money.prices.remove(&number).expect("there");
                self.end_again(entry, grid.is_some());
                self.run(grid.as_deref_mut(), now);
            }
        }
        while self.money.pay.is_none() {
            let Some(turn) = self.money.held.pop_front() else { break };
            let _ = turn.end.send(How::Came);
            self.run(grid.as_deref_mut(), now);
        }
        let mut index = 0;
        while index < self.money.payees.len() {
            let entry = &self.money.payees[index];
            let pending = entry.ids.iter().any(|id| self.name_state(*id) == NameState::Waiting);
            if pending && now < entry.deadline {
                index += 1;
                continue;
            }
            let entry = self.money.payees.remove(index);
            let _ = entry.end.send(How::Came);
            self.run(grid.as_deref_mut(), now);
        }
    }

    /// Ends a wait `money_again` found over: with what came, or as not
    /// connected without a grid.
    fn end_again(&mut self, entry: Entry, connected: bool) {
        let how = match connected {
            true => How::Came,
            false => How::Lost,
        };
        let _ = entry.end.send(Ended {
            awaited: entry.awaited,
            how,
        });
    }

    /// The waits of the payment under way and of the `prices`, for an
    /// entry point to put what it brings into.
    fn money_waits(&mut self) -> impl Iterator<Item = &mut Entry> {
        let pay = match &mut self.money.pay {
            Some(Place::Task { wait: Some(entry), .. }) => Some(entry),
            _ => None,
        };
        pay.into_iter().chain(self.money.prices.values_mut())
    }

    /// The avatar search answered: a payment that waited for it goes on.
    pub(super) fn money_found<G: Grid>(&mut self, query: Uuid, avatars: &[(Uuid, String)], grid: Option<&mut G>, now: Instant) {
        let Some(Place::Task {
            wait: Some(Entry {
                awaited: Awaited::Search { query: asked, full },
                ..
            }),
            ..
        }) = &self.money.pay
        else {
            return;
        };
        if *asked != query {
            return;
        }
        let full = full.clone();
        match exact_match(&full, avatars) {
            Some((found, proper)) => {
                self.known.insert(full, (*found, proper.clone()));
                self.money_again(grid, now);
            }
            None => {
                self.end_payment_wait(How::Nobody);
                self.run(grid, now);
            }
        }
    }

    /// Ends the wait of the payment under way with `how`.
    fn end_payment_wait(&mut self, how: How) {
        if let Some(Place::Task { wait, .. }) = &mut self.money.pay {
            if let Some(entry) = wait.take() {
                let _ = entry.end.send(Ended {
                    awaited: entry.awaited,
                    how,
                });
            }
        }
    }

    /// The avatar search failed: a payment that waited for it is refused.
    pub(super) fn money_lookup_failed(&mut self, query: Uuid, reason: &str) {
        let ours = matches!(
            &self.money.pay,
            Some(Place::Task { wait: Some(Entry { awaited: Awaited::Search { query: asked, .. }, .. }), .. }) if *asked == query
        );
        if ours {
            self.end_payment_wait(How::Failed(reason.to_string()));
            self.drive(None, None);
        }
    }

    /// The simulator has described `object`, or given up: the commands
    /// that looked for it go on, with what is known now.
    pub(super) fn money_looked<G: Grid>(&mut self, object: Uuid, grid: Option<&mut G>, now: Instant) {
        for entry in self.money_waits() {
            if let Awaited::Description { object: wanted, looked } = &mut entry.awaited {
                if *wanted == object {
                    *looked = true;
                }
            }
        }
        self.money_again(grid, now);
    }

    /// The simulator said what `object` offers to be paid.
    pub fn pay_price<G: Grid>(&mut self, object: Uuid, default: i32, buttons: &[i32], grid: Option<&mut G>, now: Instant) {
        let offered = Offer::from_reply(default, buttons);
        let mut changed = false;
        for entry in self.money_waits() {
            if let Awaited::Offer {
                root, offer: offer @ None, ..
            } = &mut entry.awaited
            {
                if *root == object {
                    *offer = Some(offered.clone());
                    changed = true;
                }
            }
        }
        if changed {
            self.money_again(grid, now);
        }
    }

    /// The simulator said whose `object` is, and its name.
    pub fn pay_owner<G: Grid>(&mut self, object: Uuid, owner: Uuid, group: Uuid, name: Option<&str>, grid: Option<&mut G>, now: Instant) {
        let owned_by = match owner.is_nil() || owner == group {
            true => OwnedBy::Group(group),
            false => OwnedBy::Avatar(owner),
        };
        let named = name.unwrap_or_default().to_string();
        let mut changed = false;
        for entry in self.money_waits() {
            if let Awaited::Offer {
                root, owner: owner @ None, ..
            } = &mut entry.awaited
            {
                if *root == object {
                    *owner = Some((owned_by, named.clone()));
                    changed = true;
                }
            }
        }
        // The payment under way is named with what came.
        if let Some(Place::Task {
            words,
            wait: Some(Entry {
                awaited: Awaited::Offer { object: paid, root, .. },
                ..
            }),
            ..
        }) = &mut self.money.pay
        {
            if *root == object {
                *words = object_words(*paid, Some(&named), Some(owned_by), None);
            }
        }
        if changed {
            self.money_again(grid, now);
        }
    }

    /// The grid reported the avatar's balance, alone or with a
    /// transaction. Answers the payment it confirms or refuses, and
    /// records what is a transaction.
    pub fn money_report(
        &mut self,
        transaction: Uuid,
        balance: i32,
        success: bool,
        description: &str,
        info: Option<&TransactionInfo>,
        own: Uuid,
    ) {
        self.money.balance = Some(i64::from(balance));
        // Second Life reports a group's fee twice with one transaction id;
        // a viewer shows such a report once, and the bot records it once.
        if !transaction.is_nil() {
            if self.money.reported.contains(&transaction) {
                crate::debug!("the grid reported the transaction {transaction} again; it is recorded once");
                return;
            }
            if self.money.reported.len() >= REPORTS_KEPT {
                self.money.reported.pop_front();
            }
            self.money.reported.push_back(transaction);
        }
        let wall = (self.money.clock)();
        let in_flight = match &self.money.pay {
            Some(Place::Task {
                wait: Some(Entry {
                    awaited: Awaited::Report(in_flight),
                    ..
                }),
                ..
            }) => Some(in_flight.clone()),
            Some(Place::Fee(fee)) => Some(fee.in_flight.clone()),
            _ => None,
        };
        match txlog::from_report(balance, success, description, info, own, in_flight.as_ref(), wall) {
            Outcome::Balance => {}
            Outcome::Other(tx) => self.money.records.push((tx, None)),
            Outcome::Ours(tx) => match self.money.pay.take() {
                Some(Place::Fee(fee)) => self.fee_reported(fee, tx, balance, description),
                place => {
                    self.money.pay = place;
                    self.end_payment_wait(How::Reported {
                        tx,
                        balance,
                        description: description.to_string(),
                    });
                    self.drive(None, None);
                }
            },
        }
    }

    /// Gives up on what waits too long: a payment sent and not reported is
    /// not confirmed; a wait for what an object's owner is called goes on
    /// without it, in `money_again`; any other is refused.
    pub fn money_due<G: Grid>(&mut self, mut grid: Option<&mut G>, now: Instant) {
        match &self.money.pay {
            Some(Place::Task { wait: Some(entry), .. }) if now >= entry.deadline && !matches!(entry.awaited, Awaited::OwnerName(_)) => {
                self.end_payment_wait(How::Late);
                self.run(grid.as_deref_mut(), now);
            }
            Some(Place::Fee(fee)) if now >= fee.deadline => {
                let Some(Place::Fee(fee)) = self.money.pay.take() else {
                    unreachable!()
                };
                let why = format!("the grid has not reported it within {} s", CONFIRM_LIMIT.as_secs());
                self.fee_unconfirmed(fee, &why);
            }
            _ => {}
        }
        let late: Vec<u64> = self
            .money
            .prices
            .iter()
            .filter(|(_, entry)| now >= entry.deadline && !matches!(entry.awaited, Awaited::OwnerName(_)))
            .map(|(number, _)| *number)
            .collect();
        for number in late {
            let entry = self.money.prices.remove(&number).expect("there");
            let _ = entry.end.send(Ended {
                awaited: entry.awaited,
                how: How::Late,
            });
            self.run(grid.as_deref_mut(), now);
        }
        self.money_again(grid, now);
    }

    /// When `money_due` next has something to do.
    pub(super) fn money_deadline(&self) -> Option<Instant> {
        let pay = match &self.money.pay {
            Some(Place::Task { wait: Some(entry), .. }) => Some(entry.deadline),
            Some(Place::Fee(fee)) => Some(fee.deadline),
            _ => None,
        };
        let prices = self.money.prices.values().map(|entry| entry.deadline);
        let payees = self.money.payees.iter().map(|entry| entry.deadline);
        pay.into_iter().chain(prices).chain(payees).min()
    }

    /// The session is gone: a payment that was sent is not confirmed, and
    /// everything else that waited is refused, one at a time.
    pub(super) fn money_lost(&mut self) {
        match self.money.pay.take() {
            Some(Place::Fee(fee)) => self.fee_unconfirmed(fee, "the session was lost before the grid confirmed it"),
            place => {
                self.money.pay = place;
                self.end_payment_wait(How::Lost);
                self.drive(None, None);
            }
        }
        // A handler's payment that waited is not sent after a later login.
        for turn in std::mem::take(&mut self.money.held) {
            let _ = turn.end.send(How::Lost);
            self.drive(None, None);
        }
        for (_, entry) in std::mem::take(&mut self.money.prices) {
            let _ = entry.end.send(Ended {
                awaited: entry.awaited,
                how: How::Lost,
            });
            self.drive(None, None);
        }
        for entry in std::mem::take(&mut self.money.payees) {
            let _ = entry.end.send(How::Lost);
            self.drive(None, None);
        }
    }

    // ------------------------------------------------------- group fees

    /// Pays `fee` to `group` by sending the join or the acceptance `how`
    /// names, with every check of a payment first, as a payment of
    /// `origin`'s through `via`. Errors refuse it, and nothing is sent
    /// then.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pay_fee<G: Grid + ?Sized>(
        &mut self,
        fee: u32,
        group: Uuid,
        name: &str,
        how: FeeFor,
        origin: Origin,
        via: Interface,
        grid: &mut G,
        now: Instant,
    ) -> Result<(), String> {
        let config = match &self.money.config {
            None => return Err("payments are not enabled: the config has no `[payments]` table".to_string()),
            Some(config) => config,
        };
        if !config.may(via) {
            return Err(format!(
                "payments are not enabled for `{via}`: `perms` in the config's `[payments]` table does not list it"
            ));
        }
        if let Some(reason) = self.under_way() {
            return Err(reason);
        }
        // A row the limit needs is written first, if it can be now; the
        // bot says whether one still waits before every command.
        let mut payment = Payment {
            amount: Some(fee),
            via,
            target: Target::Group {
                group,
                name: name.to_string(),
                how,
            },
            description: None,
            held_back: false,
        };
        let in_flight = self.send_payment(&mut payment, grid, now)?;
        self.money.pay = Some(Place::Fee(Fee {
            payment,
            origin,
            in_flight,
            deadline: now + CONFIRM_LIMIT,
        }));
        Ok(())
    }

    /// The grid reported the fee of a join it was sent: recorded, and the
    /// command that waits for the join is told.
    fn fee_reported(&mut self, fee: Fee, tx: Transaction, balance: i32, description: &str) {
        let shown = self.target_words(&fee.payment.target);
        let amount = fee.payment.amount.unwrap_or(0);
        let via = fee.payment.via;
        let Target::Group { group, .. } = fee.payment.target else { return };
        match tx.kind {
            txlog::Kind::Paid => {
                self.tell(format!("{via}: fee of L${amount} to {shown}: made, balance L${balance}"));
                self.fee_paid(group, i64::from(balance));
            }
            _ => {
                if fee.in_flight.counted > 0 {
                    self.money.ledger.release(fee.in_flight.counted);
                }
                let reason = match description.trim() {
                    "" => "the grid gave no reason".to_string(),
                    reason => reason.to_string(),
                };
                self.tell(format!("{via}: fee of L${amount} to {shown}: failed: {reason}"));
                self.fee_failed(group, &reason);
            }
        }
        self.record_ours(fee.origin, tx);
    }

    /// A fee the grid has not reported, for `why`: logged and recorded as
    /// unconfirmed; it keeps counting. The command is answered by what the
    /// grid says of the join.
    fn fee_unconfirmed(&mut self, fee: Fee, why: &str) {
        let shown = self.target_words(&fee.payment.target);
        let amount = fee.payment.amount.unwrap_or(0);
        self.tell(format!(
            "{}: fee of L${amount} to {shown}: not reported: {why}; it counts as paid",
            fee.payment.via
        ));
        let wall = (self.money.clock)();
        let tx = fee.in_flight.unconfirmed(wall);
        self.record_ours(fee.origin, tx);
    }

    /// The grid refused the join a fee was sent with: the fee is recorded
    /// as failed and stops counting.
    pub(super) fn fee_refused(&mut self, group: Uuid, reason: &str) {
        let ours = matches!(
            &self.money.pay,
            Some(Place::Fee(Fee { payment: Payment { target: Target::Group { group: g, .. }, .. }, .. })) if *g == group
        );
        if !ours {
            return;
        }
        let Some(Place::Fee(fee)) = self.money.pay.take() else { return };
        let flight = &fee.in_flight;
        if flight.counted > 0 {
            self.money.ledger.release(flight.counted);
        }
        let shown = self.target_words(&fee.payment.target);
        self.tell(format!(
            "{}: fee of L${} to {shown}: failed: {reason}",
            fee.payment.via,
            fee.payment.amount.unwrap_or(0)
        ));
        let wall = (self.money.clock)();
        let record = Transaction {
            kind: txlog::Kind::Failed,
            counted: 0,
            text: format!("{}: {reason}", flight.fallback),
            ..flight.unconfirmed(wall)
        };
        self.record_ours(fee.origin, record);
    }

    /// The bot stops: a payment that was sent is recorded as unconfirmed,
    /// and the handlers' payments that waited are dropped unsent, their
    /// replies with them.
    pub fn money_stop(&mut self) {
        self.money.held.clear();
        self.drive(None, None);
        match self.money.pay.take() {
            Some(Place::Fee(fee)) => self.fee_unconfirmed(fee, "the bot stopped before the grid confirmed it"),
            place => {
                self.money.pay = place;
                self.end_payment_wait(How::Stopping);
                self.drive(None, None);
            }
        }
    }
}

/// An object as the log and the answers name it, with as much as is known
/// of it.
fn object_words(object: Uuid, name: Option<&str>, owner: Option<OwnedBy>, owner_name: Option<&str>) -> String {
    let object = match name {
        Some(name) => format!("{name} <{object}>"),
        None => format!("the object {object}"),
    };
    match owner {
        Some(OwnedBy::Avatar(id)) => format!("{object} of {}", whom(id, owner_name.unwrap_or_default())),
        Some(OwnedBy::Group(group)) => format!("{object} of the group {group}"),
        None => object,
    }
}

/// The refusal of a payment to a UUID the grid knows no avatar by.
fn no_avatar(uuid: Uuid) -> String {
    format!(
        "the grid knows no avatar by the UUID {uuid}; an object is paid with {}",
        "`pay AMOUNT object UUID`"
    )
}

/// Why a command whose wait for `awaited` ran out of time is refused.
fn too_late(target: &Target, awaited: &Awaited) -> String {
    match (awaited, target) {
        (Awaited::Search { .. }, Target::Avatar { given, .. }) => format!(
            "the grid did not answer the lookup of \"{given}\" within {} s",
            LOOKUP_LIMIT.as_secs()
        ),
        (Awaited::Avatar(id), _) => format!(
            "the grid has not said within {} s whether it knows an avatar {id}",
            NAME_LIMIT.as_secs()
        ),
        (Awaited::Description { object, .. }, _) => format!("the object {object} is not known to the bot"),
        (Awaited::Offer { object, .. }, _) => format!(
            "the simulator did not say within {} s what the object {object} offers and whose it is",
            OFFER_LIMIT.as_secs()
        ),
        _ => "its time is up".to_string(),
    }
}

/// The answer to a payment that was sent, with the warning first when
/// RLV held its description back.
fn warned(payment: &Payment, answer: String) -> String {
    match payment.held_back {
        true => format!("{DESCRIPTION_BLOCKED}\n{answer}"),
        false => answer,
    }
}

/// Whether the RLV restrictions in force hold back every payment's
/// description: `sendim` is held, with or without exceptions.
pub fn descriptions_blocked(restrictions: Option<&crate::rlv::Restrictions>) -> bool {
    Limits::new(restrictions, None).in_force("sendim").is_some()
}

/// What the grid has said about an avatar's name.
#[derive(Debug, Clone, PartialEq)]
enum NameState {
    Known(String),
    /// The grid knows no avatar by that UUID.
    NoAvatar,
    /// The lookup came to nothing.
    Failed,
    Waiting,
}

#[cfg(test)]
mod tests;
