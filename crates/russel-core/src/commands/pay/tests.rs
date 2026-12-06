//! The payment commands against a fake grid.

use super::*;
use crate::commands::testing::{Call, FakeGrid};
use crate::payments::{Other, PaymentsConfig};
use crate::perms::Entry;
use crate::txlog::Kind;
use std::sync::mpsc::{self, Receiver};

/// 2026-12-01T12:00:00Z.
const T0: u64 = 1_796_126_400;

fn id(byte: u8) -> Uuid {
    Uuid::from_bytes([byte; 16])
}

fn jane() -> Uuid {
    id(0x71)
}

fn john() -> Uuid {
    id(0x72)
}

fn jar() -> Uuid {
    id(0xC0)
}

fn vendor() -> Uuid {
    id(0xC1)
}

fn names(legacy: &str, display: &str) -> Names {
    Names {
        legacy: legacy.into(),
        display: display.into(),
    }
}

fn entry(text: &str) -> Entry {
    Entry::parse(text).unwrap()
}

fn config() -> PaymentsConfig {
    PaymentsConfig {
        limit: Some(1000),
        renew: None,
        perms: [true, true, true, true],
        whitelist: None,
        blacklist: Vec::new(),
        unlimited: Vec::new(),
    }
}

struct Rig {
    commands: Commands,
    grid: FakeGrid,
    now: Instant,
}

impl Rig {
    fn new(config: PaymentsConfig) -> Rig {
        let mut commands = Commands::default();
        commands.set_payments(Some(config.clone()), Ledger::from_config(&config));
        commands.set_clock(|| T0);
        // The tip jar and the vendor are described, and take money.
        let grid = FakeGrid {
            money: vec![(jar(), jar(), true), (vendor(), vendor(), true)],
            ..FakeGrid::default()
        };
        Rig {
            commands,
            grid,
            now: Instant::now(),
        }
    }

    fn run(&mut self, via: Interface, request: Request) -> Receiver<Response> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .money_command(Origin::Operator, via, request, reply, Some(&mut self.grid), self.now);
        answer
    }

    fn pay(&mut self, amount: u32, payee: PayTo) -> Receiver<Response> {
        self.run(
            Interface::Ctl,
            Request::Pay {
                amount,
                payee,
                description: None,
            },
        )
    }

    fn pay_avatar(&mut self, amount: u32, who: &str) -> Receiver<Response> {
        self.pay(amount, PayTo::Avatar(who.to_string()))
    }

    fn calls(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.grid.calls)
    }

    fn named(&mut self, found: &[(Uuid, Names)], missing: &[Uuid]) {
        self.commands.names_resolved(found, missing, Some(&mut self.grid), self.now);
    }

    fn found(&mut self, query: Uuid, avatars: &[(Uuid, String)]) {
        self.commands.avatars_found(query, avatars, Some(&mut self.grid), self.now);
    }

    fn report(&mut self, balance: i32, success: bool, description: &str, info: Option<TransactionInfo>) {
        let own = self.grid.own;
        self.commands
            .money_report(Uuid::nil(), balance, success, description, info.as_ref(), own);
    }

    /// The grid's confirmation of a payment of the bot.
    fn confirm(&mut self, to: Uuid, amount: i32, balance: i32) {
        let info = gift(self.grid.own, to, amount);
        self.report(balance, true, "You paid.", Some(info));
    }

    fn wait(&mut self, by: Duration) {
        self.now += by;
        self.commands.money_due(Some(&mut self.grid), self.now);
    }

    fn left(&self) -> String {
        self.commands.limit_text()
    }

    /// A payment to Jane by UUID, sent.
    fn paid_jane(&mut self, amount: u32) -> Receiver<Response> {
        let answer = self.pay_avatar(amount, &jane().to_string());
        self.named(&[(jane(), names("Jane Doe", "JD"))], &[]);
        assert_eq!(self.calls(), [Call::Pay(jane(), amount as i32, TRANSACTION_GIFT, String::new())]);
        answer
    }

    /// Answers what an object asked about offers and whose it is.
    fn describe(&mut self, root: Uuid, default: i32, buttons: &[i32], owner: Uuid, name: &str) {
        self.commands.pay_price(root, default, buttons, Some(&mut self.grid), self.now);
        self.commands
            .pay_owner(root, owner, Uuid::nil(), Some(name), Some(&mut self.grid), self.now);
    }
}

/// The query of the one avatar search sent since the last call.
fn find(rig: &mut Rig) -> Uuid {
    match &rig.calls()[..] {
        [Call::Find(query, _)] => *query,
        other => panic!("expected one search, got {other:?}"),
    }
}

fn gift(source: Uuid, dest: Uuid, amount: i32) -> TransactionInfo {
    TransactionInfo {
        kind: TRANSACTION_GIFT,
        source,
        source_group: false,
        dest,
        dest_group: false,
        amount,
        item: String::new(),
    }
}

fn ok(answer: &Receiver<Response>) -> String {
    match answer.try_recv() {
        Ok(Response::Ok(text)) => text.unwrap_or_default(),
        other => panic!("expected success, got {other:?}"),
    }
}

fn error(answer: &Receiver<Response>) -> String {
    match answer.try_recv() {
        Ok(Response::Error(reason)) => reason,
        other => panic!("expected an error, got {other:?}"),
    }
}

fn waiting(answer: &Receiver<Response>) {
    assert_eq!(answer.try_recv(), Err(mpsc::TryRecvError::Empty));
}

// -------------------------------------------------------- paying an avatar

#[test]
fn by_name() {
    let mut rig = Rig::new(config());
    let answer = rig.pay_avatar(25, "jane.doe");
    let query = match &rig.calls()[..] {
        [Call::Find(query, name)] if name == "jane doe" => *query,
        other => panic!("{other:?}"),
    };
    waiting(&answer);
    rig.found(query, &[(id(0x7F), "Jane Doester".into()), (jane(), "Jane Doe".into())]);
    assert_eq!(rig.calls(), [Call::Pay(jane(), 25, TRANSACTION_GIFT, String::new())]);
    waiting(&answer);
    rig.confirm(jane(), 25, 975);
    let text = ok(&answer);
    assert!(
        text.contains("L$25") && text.contains("Jane Doe") && text.contains("L$975"),
        "{text}"
    );
    let records = rig.commands.take_records();
    assert_eq!(records.len(), 1);
    assert_eq!((records[0].kind, records[0].amount, records[0].counted), (Kind::Paid, 25, 25));
    assert_eq!(records[0].balance, Some(975));
    assert_eq!(rig.commands.balance(), Some(975));
}

#[test]
fn by_uuid_the_answer_names_her() {
    let mut rig = Rig::new(config());
    let answer = rig.paid_jane(25);
    rig.confirm(jane(), 25, 975);
    assert!(ok(&answer).contains(&format!("Jane Doe <{}>", jane())));
}

#[test]
fn unknown_name() {
    let mut rig = Rig::new(config());
    let answer = rig.pay_avatar(25, "Nobody Here");
    let query = find(&mut rig);
    rig.found(query, &[]);
    assert!(error(&answer).contains("Nobody Here"));
    assert_eq!(rig.calls(), []);
}

#[test]
fn the_avatar_itself_is_no_payee() {
    let mut rig = Rig::new(config());
    let own = rig.grid.own;
    assert!(error(&rig.pay_avatar(10, &own.to_string())).contains("cannot pay itself"));
    let answer = rig.pay_avatar(10, "Sit Bot");
    let query = find(&mut rig);
    rig.found(query, &[(own, "Sit Bot".into())]);
    assert!(error(&answer).contains("cannot pay itself"));
    assert_eq!(rig.calls(), []);
}

#[test]
fn the_uuid_of_an_object_is_no_avatar() {
    let mut rig = Rig::new(config());
    let answer = rig.pay_avatar(10, &jar().to_string());
    assert_eq!(rig.commands.take_name_lookups(), [jar()]);
    rig.named(&[], &[jar()]);
    let reason = error(&answer);
    assert!(
        reason.contains("knows no avatar") && reason.contains("pay AMOUNT object UUID"),
        "{reason}"
    );
    assert_eq!(rig.calls(), []);
}

#[test]
fn a_uuid_the_grid_says_nothing_about_within_five_seconds() {
    let mut rig = Rig::new(config());
    let answer = rig.pay_avatar(10, &john().to_string());
    rig.wait(NAME_LIMIT - Duration::from_millis(1));
    waiting(&answer);
    rig.wait(Duration::from_millis(1));
    assert!(error(&answer).contains("5 s"));
    assert_eq!(rig.calls(), []);
}

#[test]
fn paying_needs_the_avatar_in_a_region() {
    let mut rig = Rig::new(config());
    rig.grid.offline = true;
    assert_eq!(error(&rig.pay_avatar(10, "Jane Doe")), NOT_CONNECTED);
    assert_eq!(error(&rig.run(Interface::Ctl, Request::Prices(jar().to_string()))), NOT_CONNECTED);
    assert_eq!(error(&rig.run(Interface::Ctl, Request::Payees)), NOT_CONNECTED);
    let (reply, answer) = mpsc::channel();
    rig.commands
        .money_command::<FakeGrid>(Origin::Operator, Interface::Ctl, Request::Payees, reply, None, rig.now);
    assert_eq!(error(&answer), NOT_CONNECTED);
    assert_eq!(rig.calls(), []);
}

// ----------------------------------------------------------- the balance

#[test]
fn paying_more_than_the_avatar_has() {
    let mut rig = Rig::new(config());
    rig.report(5, true, "", None);
    assert_eq!(rig.commands.take_records(), []);
    let answer = rig.pay_avatar(25, &jane().to_string());
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    assert!(error(&answer).contains("L$5"));
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.left(), "L$1000");
}

// --------------------------------------------------- one payment at a time

#[test]
fn one_payment_at_a_time() {
    let mut rig = Rig::new(config());
    let first = rig.paid_jane(10);
    let second = rig.pay_avatar(10, "John Roe");
    assert!(error(&second).contains("under way"));
    assert_eq!(rig.calls(), []);
    rig.confirm(jane(), 10, 990);
    ok(&first);
    // And then the next one goes.
    rig.commands.take_name_lookups();
    rig.pay_avatar(10, &john().to_string());
    assert_eq!(rig.commands.take_name_lookups(), [john()]);
}

// ------------------------------------------------------ outcome of a payment

#[test]
fn the_grid_refuses() {
    let mut rig = Rig::new(config());
    let answer = rig.paid_jane(400);
    assert_eq!(rig.left(), "L$600");
    rig.report(1000, false, "Insufficient funds", Some(gift(rig.grid.own, jane(), 400)));
    assert!(error(&answer).contains("Insufficient funds"));
    assert_eq!(rig.left(), "L$1000");
    let records = rig.commands.take_records();
    assert_eq!((records[0].kind, records[0].counted), (Kind::Failed, 0));
}

#[test]
fn the_grid_says_nothing() {
    let mut rig = Rig::new(config());
    let answer = rig.paid_jane(400);
    rig.wait(CONFIRM_LIMIT - Duration::from_millis(1));
    waiting(&answer);
    rig.wait(Duration::from_millis(1));
    let reason = error(&answer);
    assert!(reason.contains("was sent") && reason.contains("counts as paid"), "{reason}");
    assert_eq!(rig.left(), "L$600");
    let records = rig.commands.take_records();
    assert_eq!(
        (records[0].kind, records[0].amount, records[0].counted, records[0].balance),
        (Kind::Unconfirmed, 400, 400, None)
    );
    // A confirmation that comes later is a transaction of its own and
    // counts nothing more.
    rig.confirm(jane(), 400, 600);
    let late = rig.commands.take_records();
    assert_eq!((late[0].kind, late[0].counted), (Kind::Spent, 0));
    assert_eq!(rig.left(), "L$600");
}

#[test]
fn kicked_while_waiting() {
    let mut rig = Rig::new(config());
    let answer = rig.paid_jane(25);
    rig.commands.session_lost();
    let reason = error(&answer);
    assert!(reason.contains("was sent") && reason.contains("session was lost"), "{reason}");
    assert_eq!(rig.commands.take_records()[0].kind, Kind::Unconfirmed);
}

#[test]
fn stopped_while_a_payment_waits() {
    let mut rig = Rig::new(config());
    let answer = rig.paid_jane(25);
    rig.commands.money_stop();
    assert!(error(&answer).contains("stopped"));
    assert_eq!(rig.commands.take_records()[0].kind, Kind::Unconfirmed);
}

// ---------------------------------------------------------- the operator log

#[test]
fn payments_appear_in_the_operator_log() {
    let mut rig = Rig::new(config());
    let answer = rig.paid_jane(25);
    rig.confirm(jane(), 25, 975);
    ok(&answer);
    let told = rig.commands.take_told();
    let who = format!("Jane Doe <{}>", jane());
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[0].starts_with(&format!("ctl: pay L$25 to {who}: sent")), "{told:?}");
    assert_eq!(told[1], format!("ctl: pay L$25 to {who}: made, balance L$975"));
}

#[test]
fn a_refusal_for_the_limit_is_logged_with_the_interface() {
    let mut rig = Rig::new(PaymentsConfig {
        limit: Some(100),
        ..config()
    });
    let (reply, answer) = mpsc::channel();
    let request = Request::Pay {
        amount: 500,
        payee: PayTo::Avatar(jane().to_string()),
        description: None,
    };
    rig.commands
        .money_command(Origin::Operator, Interface::Web, request, reply, Some(&mut rig.grid), rig.now);
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    assert!(error(&answer).contains("L$100"));
    let told = rig.commands.take_told();
    assert_eq!(told.len(), 1);
    assert!(
        told[0].starts_with("web: pay L$500 to Jane Doe <") && told[0].contains("limit"),
        "{told:?}"
    );
}

// ----------------------------------------------------------------- limit

#[test]
fn within_and_over_the_limit() {
    let mut rig = Rig::new(config());
    let answer = rig.paid_jane(900);
    rig.confirm(jane(), 900, 100);
    ok(&answer);
    rig.report(5000, true, "", None);
    let answer = rig.pay_avatar(101, &jane().to_string());
    let reason = error(&answer);
    assert!(reason.contains("L$100"), "{reason}");
    assert_eq!(rig.calls(), []);
    let answer = rig.pay_avatar(100, &jane().to_string());
    assert_eq!(rig.calls(), [Call::Pay(jane(), 100, TRANSACTION_GIFT, String::new())]);
    waiting(&answer);
    assert_eq!(rig.left(), "L$0");
}

#[test]
fn the_renewal_is_named_when_refused() {
    let mut rig = Rig::new(PaymentsConfig {
        renew: Some(Duration::from_secs(7 * 86_400)),
        ..config()
    });
    let answer = rig.paid_jane(1000);
    rig.confirm(jane(), 1000, 0);
    ok(&answer);
    rig.report(5000, true, "", None);
    let reason = error(&rig.pay_avatar(1, &jane().to_string()));
    assert!(reason.contains("2026-12-08T12:00:00Z"), "{reason}");
}

#[test]
fn the_unlimited_list_with_the_limit_used_up() {
    let mut rig = Rig::new(PaymentsConfig {
        limit: Some(100),
        unlimited: vec![entry("Jane Doe")],
        ..config()
    });
    rig.report(10_000, true, "", None);
    let answer = rig.pay_avatar(100, &john().to_string());
    rig.named(&[(john(), names("John Roe", ""))], &[]);
    rig.calls();
    rig.confirm(john(), 100, 9900);
    ok(&answer);
    assert_eq!(rig.left(), "L$0");
    let answer = rig.paid_jane(5000);
    rig.confirm(jane(), 5000, 4900);
    ok(&answer);
    assert_eq!(rig.left(), "L$0");
    let records = rig.commands.take_records();
    assert_eq!(records.iter().map(|r| r.counted).collect::<Vec<_>>(), [100, 0]);
}

#[test]
fn a_limit_of_zero() {
    let mut rig = Rig::new(PaymentsConfig {
        limit: Some(0),
        unlimited: vec![entry("Jane Doe")],
        ..config()
    });
    let answer = rig.paid_jane(5);
    waiting(&answer);
    rig.confirm(jane(), 5, 995);
    ok(&answer);
    let answer = rig.pay_avatar(5, &john().to_string());
    rig.named(&[(john(), names("John Roe", ""))], &[]);
    assert!(error(&answer).contains("L$0"));
}

#[test]
fn unlimited_refuses_nothing_for_the_limit() {
    let mut rig = Rig::new(PaymentsConfig { limit: None, ..config() });
    let answer = rig.paid_jane(5000);
    waiting(&answer);
    assert_eq!(rig.left(), "unlimited");
}

// ---------------------------------------------------------------- lists

#[test]
fn blacklisted_avatar() {
    let mut rig = Rig::new(PaymentsConfig {
        blacklist: vec![entry("John Roe")],
        limit: None,
        ..config()
    });
    let answer = rig.pay_avatar(1, "John Roe");
    let query = find(&mut rig);
    rig.found(query, &[(john(), "John Roe".into())]);
    let reason = error(&answer);
    assert!(reason.contains("John Roe") && reason.contains("blacklist"), "{reason}");
    assert_eq!(rig.calls(), []);
}

#[test]
fn not_on_the_whitelist() {
    let mut rig = Rig::new(PaymentsConfig {
        whitelist: Some(vec![entry("Jane Doe")]),
        ..config()
    });
    let answer = rig.pay_avatar(1, &john().to_string());
    rig.named(&[(john(), names("John Roe", "Jane Doe"))], &[]);
    let reason = error(&answer);
    assert!(reason.contains("John Roe") && reason.contains("not on the whitelist"), "{reason}");
}

#[test]
fn the_grid_does_not_name_the_owner_a_list_needs() {
    let mut rig = Rig::new(PaymentsConfig {
        blacklist: vec![entry("John Roe")],
        ..config()
    });
    let answer = rig.pay(10, PayTo::Object(jar()));
    rig.calls();
    rig.describe(jar(), -2, &[-2; 4], john(), "Tip Jar");
    assert_eq!(rig.commands.take_name_lookups(), [john()]);
    rig.wait(NAME_LIMIT - Duration::from_millis(1));
    waiting(&answer);
    rig.wait(Duration::from_millis(1));
    assert!(error(&answer).contains("could not be checked"));
    assert_eq!(rig.calls(), []);
}

// -------------------------------------------------------- paying an object

#[test]
fn a_tip_jar() {
    let mut rig = Rig::new(config());
    let answer = rig.pay(10, PayTo::Object(jar()));
    assert_eq!(rig.calls(), [Call::PayPrice(jar()), Call::OwnerOf(jar())]);
    rig.describe(jar(), -2, &[-2; 4], jane(), "Tip Jar");
    rig.named(&[(jane(), names("Jane Doe", "JD"))], &[]);
    assert_eq!(rig.calls(), [Call::Pay(jar(), 10, TRANSACTION_PAY_OBJECT, "Tip Jar".into())]);
    // The grid names the owner as the payee.
    let info = TransactionInfo {
        kind: TRANSACTION_PAY_OBJECT,
        ..gift(rig.grid.own, jane(), 10)
    };
    rig.report(990, true, "You paid Tip Jar.", Some(info));
    let text = ok(&answer);
    assert!(text.contains("L$10") && text.contains("Tip Jar") && text.contains("Jane Doe") && text.contains("L$990"));
    let record = &rig.commands.take_records()[0];
    assert_eq!(
        (record.party, record.object_name.as_str(), record.object, record.code),
        (Some(jane()), "Tip Jar", Some(jar()), TRANSACTION_PAY_OBJECT)
    );
}

#[test]
fn an_object_out_of_range_or_unknown() {
    let mut rig = Rig::new(config());
    rig.grid.look = Ok(Look::GaveUp);
    let stray = id(0xEE);
    let reason = error(&rig.pay(10, PayTo::Object(stray)));
    assert!(reason.contains("not known"), "{reason}");
    // One the scan has yet to turn up, and does not.
    rig.grid.look = Ok(Look::Waiting);
    let answer = rig.pay(10, PayTo::Object(stray));
    assert_eq!(rig.calls(), [Call::LookFor(stray), Call::LookFor(stray)]);
    waiting(&answer);
    rig.commands.not_described(stray, Some(&mut rig.grid), rig.now);
    assert!(error(&answer).contains("not known"));
    assert_eq!(rig.calls(), []);
}

#[test]
fn an_object_described_after_a_look() {
    let mut rig = Rig::new(config());
    let late = id(0xED);
    let answer = rig.pay(10, PayTo::Object(late));
    rig.calls();
    rig.grid.money.push((late, late, true));
    rig.commands.described(late, Some(&mut rig.grid), rig.now);
    assert_eq!(rig.calls(), [Call::PayPrice(late), Call::OwnerOf(late)]);
    waiting(&answer);
}

#[test]
fn only_objects_that_take_money() {
    let mut rig = Rig::new(config());
    let bench = id(0xBE);
    rig.grid.money.push((bench, bench, false));
    assert!(error(&rig.pay(10, PayTo::Object(bench))).contains("does not take money"));
    assert!(error(&rig.run(Interface::Ctl, Request::Prices(bench.to_string()))).contains("does not take money"));
    // A child prim of a vendor whose root takes money.
    let child = id(0xC2);
    rig.grid.money.push((child, vendor(), true));
    let answer = rig.pay(100, PayTo::Object(child));
    assert_eq!(rig.calls(), [Call::PayPrice(vendor()), Call::OwnerOf(vendor())]);
    rig.describe(vendor(), -1, &[100, 250, -1, -1], jane(), "Hat Vendor");
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    assert_eq!(rig.calls(), [Call::Pay(child, 100, TRANSACTION_PAY_OBJECT, "Hat Vendor".into())]);
    waiting(&answer);
}

#[test]
fn the_simulator_does_not_say_what_the_object_offers() {
    let mut rig = Rig::new(config());
    let answer = rig.pay(10, PayTo::Object(jar()));
    rig.wait(OFFER_LIMIT - Duration::from_millis(1));
    waiting(&answer);
    rig.wait(Duration::from_millis(1));
    assert!(error(&answer).contains("10 s"));
    assert_eq!(rig.calls(), [Call::PayPrice(jar()), Call::OwnerOf(jar())]);
}

#[test]
fn only_an_amount_the_object_offers() {
    let mut rig = Rig::new(config());
    let answer = rig.pay(120, PayTo::Object(vendor()));
    rig.describe(vendor(), -1, &[100, 250, -1, -1], jane(), "Hat Vendor");
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    let reason = error(&answer);
    assert!(reason.contains("L$100") && reason.contains("L$250"), "{reason}");
    rig.calls();
    let answer = rig.pay(37, PayTo::Object(jar()));
    rig.describe(jar(), -2, &[-2; 4], jane(), "Tip Jar");
    assert_eq!(rig.calls()[2], Call::Pay(jar(), 37, TRANSACTION_PAY_OBJECT, "Tip Jar".into()));
    waiting(&answer);
}

// -------------------------------------------------------------- prices

fn prices(rig: &mut Rig, object: Uuid) -> Receiver<Response> {
    rig.run(Interface::Ctl, Request::Prices(object.to_string()))
}

#[test]
fn prices_of_a_vendor() {
    let mut rig = Rig::new(config());
    let answer = prices(&mut rig, vendor());
    rig.describe(vendor(), -1, &[100, 250, -1, -1], jane(), "Hat Vendor");
    waiting(&answer);
    rig.named(&[(jane(), names("Jane Doe", "JD"))], &[]);
    assert_eq!(
        ok(&answer),
        "object: Hat Vendor\nowner: Jane Doe\nprices: 100, 250\nother amounts: no"
    );
    assert!(!rig.calls().iter().any(|call| matches!(call, Call::Pay(..))));
}

#[test]
fn prices_with_a_suggested_amount_a_tab_and_a_group() {
    let mut rig = Rig::new(config());
    let answer = prices(&mut rig, jar());
    rig.commands.pay_price(jar(), 50, &[-1; 4], Some(&mut rig.grid), rig.now);
    let group = id(0x66);
    rig.commands
        .pay_owner(jar(), group, group, Some("Tip\tJar\n"), Some(&mut rig.grid), rig.now);
    assert_eq!(
        ok(&answer),
        format!("object: Tip\\tJar\\n\nowner: group {group}\nprices: none\nother amounts: yes, suggested 50")
    );
}

#[test]
fn prices_name_the_owner_by_uuid_when_the_grid_does_not_name_it() {
    let mut rig = Rig::new(config());
    let answer = prices(&mut rig, jar());
    rig.describe(jar(), -2, &[-2; 4], john(), "Tip Jar");
    rig.wait(NAME_LIMIT);
    assert!(ok(&answer).contains(&format!("owner: {john}", john = john())));
}

#[test]
fn prices_are_not_held_back_by_a_payment() {
    let mut rig = Rig::new(config());
    let paying = rig.paid_jane(10);
    let answer = prices(&mut rig, jar());
    rig.describe(jar(), -2, &[-2; 4], jane(), "Tip Jar");
    assert!(ok(&answer).contains("prices: 1, 5, 10, 20"));
    waiting(&paying);
}

#[test]
fn prices_take_a_uuid() {
    let mut rig = Rig::new(config());
    let answer = rig.run(Interface::Ctl, Request::Prices("Tip Jar".into()));
    assert!(error(&answer).contains("UUID"));
}

#[test]
fn offers_read_as_a_viewer_reads_them() {
    let offer = Offer::from_reply(-1, &[100, 250, -1, -1]);
    assert_eq!((offer.quick.clone(), offer.other), (vec![100, 250], Other::No));
}

// --------------------------------------------------------------- payees

#[test]
fn payees_by_name_and_uuid() {
    let mut rig = Rig::new(PaymentsConfig {
        whitelist: Some(vec![entry("Jane Doe"), Entry::Id(john()), Entry::Id(vendor())]),
        unlimited: vec![entry("jane.doe")],
        ..config()
    });
    let answer = rig.run(Interface::Ctl, Request::Payees);
    waiting(&answer);
    assert_eq!(rig.commands.take_name_lookups(), [john(), vendor()]);
    rig.named(&[(john(), names("John Roe", "Johnny"))], &[vendor()]);
    assert_eq!(
        ok(&answer),
        format!("?\tJane Doe\twhitelist,unlimited\n{}\tJohn Roe\twhitelist", john())
    );
}

#[test]
fn payees_without_lists() {
    let mut rig = Rig::new(config());
    assert_eq!(rig.run(Interface::Ctl, Request::Payees).try_recv(), Ok(Response::Ok(None)));
}

#[test]
fn payees_give_up_on_names_after_five_seconds() {
    let mut rig = Rig::new(PaymentsConfig {
        unlimited: vec![Entry::Id(john())],
        ..config()
    });
    let answer = rig.run(Interface::Ctl, Request::Payees);
    rig.wait(NAME_LIMIT);
    assert_eq!(answer.try_recv(), Ok(Response::Ok(None)));
}

#[test]
fn the_pages_own_payees_leave_no_log_line() {
    let mut rig = Rig::new(PaymentsConfig {
        whitelist: Some(vec![entry("Jane Doe")]),
        ..config()
    });
    let (reply, answer) = mpsc::channel();
    rig.commands
        .money_command(Origin::Page, Interface::Web, Request::Payees, reply, Some(&mut rig.grid), rig.now);
    assert_eq!(ok(&answer), "?\tJane Doe\twhitelist");
    assert_eq!(rig.commands.take_told(), Vec::<String>::new());
}

// ------------------------------------------------- the limit needs its record

#[test]
fn a_payment_that_counts_waits_for_the_record_of_the_last() {
    let mut rig = Rig::new(PaymentsConfig {
        unlimited: vec![entry("Jane Doe")],
        ..config()
    });
    rig.commands.set_unwritten(Some(PathBuf::from("/var/tx.tsv")));
    let answer = rig.pay_avatar(10, &john().to_string());
    rig.named(&[(john(), names("John Roe", ""))], &[]);
    assert!(error(&answer).contains("/var/tx.tsv"));
    assert_eq!(rig.calls(), []);
    // A payment that does not count goes.
    let answer = rig.paid_jane(10);
    waiting(&answer);
    rig.confirm(jane(), 10, 990);
    ok(&answer);
    // Once the row is written, so does one that counts.
    rig.commands.set_unwritten(None);
    rig.pay_avatar(10, &john().to_string());
    assert_eq!(rig.calls(), [Call::Pay(john(), 10, TRANSACTION_GIFT, String::new())]);
}

#[test]
fn received_payments_are_recorded() {
    let mut rig = Rig::new(config());
    rig.report(1250, true, "Jane Doe paid you L$50.", Some(gift(jane(), rig.grid.own, 50)));
    let records = rig.commands.take_records();
    assert_eq!((records[0].kind, records[0].party), (Kind::Received, Some(jane())));
    assert_eq!(rig.commands.balance(), Some(1250));
}

#[test]
fn a_transaction_reported_again_is_recorded_once() {
    let mut rig = Rig::new(config());
    let own = rig.grid.own;
    let info = gift(jane(), own, 50);
    let text = "Jane Doe paid you L$50.";
    let report = |rig: &mut Rig, id: Uuid, balance: i32| {
        rig.commands.money_report(id, balance, true, text, Some(&info), own);
        rig.commands.take_records().len()
    };
    assert_eq!(report(&mut rig, id(0x01), 1250), 1);
    // Again: not recorded, the balance taken.
    assert_eq!(report(&mut rig, id(0x01), 1260), 0);
    assert_eq!(rig.commands.balance(), Some(1260));
    // Reports without an id are never taken for one another.
    assert_eq!(report(&mut rig, Uuid::nil(), 1300), 1);
    assert_eq!(report(&mut rig, Uuid::nil(), 1350), 1);
    // The 30 ids reported last are kept.
    for byte in 0x02..=0x1F {
        assert_eq!(report(&mut rig, id(byte), 1400), 1);
    }
    assert_eq!(report(&mut rig, id(0x02), 1400), 0);
    assert_eq!(report(&mut rig, id(0x01), 1400), 1);
}

// ------------------------------------------------- description of a payment

fn hold(rig: &mut Rig, behaviour: &str, option: Option<&str>) {
    rig.grid.kept.set(crate::rlv::Who::Object(id(0xCC)), "Collar", behaviour, option);
}

/// A payment of `amount` to `to` by UUID, with `description`, sent.
fn paid_with(rig: &mut Rig, to: Uuid, name: &str, amount: u32, description: &str) -> Receiver<Response> {
    let request = Request::Pay {
        amount,
        payee: PayTo::Avatar(to.to_string()),
        description: Some(description.to_string()),
    };
    let answer = rig.run(Interface::Ctl, request);
    rig.named(&[(to, names(name, ""))], &[]);
    answer
}

#[test]
fn a_description_goes_with_the_payment() {
    let mut rig = Rig::new(config());
    let answer = paid_with(&mut rig, jane(), "Jane Doe", 25, "for the hat");
    assert_eq!(rig.calls(), [Call::Pay(jane(), 25, TRANSACTION_GIFT, "for the hat".into())]);
    rig.confirm(jane(), 25, 975);
    let text = ok(&answer);
    assert!(text.starts_with("paid L$25"), "{text}");
    let told = rig.commands.take_told();
    assert!(told[0].contains("with the description \"for the hat\""), "{told:?}");
    // The record says what was sent, as a viewer shows the payment.
    assert_eq!(rig.commands.take_records()[0].text, "You paid: for the hat");
}

#[test]
fn rlv_holds_the_description_back_and_the_answer_warns() {
    let mut rig = Rig::new(config());
    hold(&mut rig, "sendim", None);
    let answer = paid_with(&mut rig, jane(), "Jane Doe", 25, "for the hat");
    assert_eq!(rig.calls(), [Call::Pay(jane(), 25, TRANSACTION_GIFT, String::new())]);
    rig.confirm(jane(), 25, 975);
    let text = ok(&answer);
    assert!(
        text.starts_with("warning: Payment description is blocked by RLV\npaid L$25"),
        "{text}"
    );
    assert!(rig.commands.take_told()[0].contains("without its description, which RLV holds back"));
    // Whatever the answer is: here, not confirmed.
    let answer = paid_with(&mut rig, jane(), "Jane Doe", 5, "again");
    rig.calls();
    rig.wait(CONFIRM_LIMIT);
    assert!(error(&answer).starts_with(DESCRIPTION_BLOCKED));
    // Without a description there is nothing to warn about.
    let answer = rig.paid_jane(1);
    rig.confirm(jane(), 1, 969);
    assert!(ok(&answer).starts_with("paid"));
}

#[test]
fn sendimto_and_exceptions_count_for_the_payee() {
    // Barred from Jane only.
    let mut rig = Rig::new(config());
    hold(&mut rig, "sendimto", Some(&jane().to_string()));
    paid_with(&mut rig, jane(), "Jane Doe", 5, "hi");
    assert_eq!(rig.calls(), [Call::Pay(jane(), 5, TRANSACTION_GIFT, String::new())]);
    rig.confirm(jane(), 5, 995);
    paid_with(&mut rig, john(), "John Roe", 5, "hi");
    assert_eq!(rig.calls(), [Call::Pay(john(), 5, TRANSACTION_GIFT, "hi".into())]);
    assert!(!descriptions_blocked(rig.grid.restrictions()));
    // Everyone but Jane: the command sends hers, though the page is told
    // that descriptions are blocked.
    let mut rig = Rig::new(config());
    hold(&mut rig, "sendim", None);
    hold(&mut rig, "sendim", Some(&jane().to_string()));
    paid_with(&mut rig, jane(), "Jane Doe", 5, "hi");
    assert_eq!(rig.calls(), [Call::Pay(jane(), 5, TRANSACTION_GIFT, "hi".into())]);
    assert!(descriptions_blocked(rig.grid.restrictions()));
    // RLV off: nothing is in force.
    assert!(!descriptions_blocked(None));
}

// ------------------------------------------------- a handler's payment waits

fn handler() -> Origin {
    Origin::Handler(crate::handler::Standing::Held)
}

impl Rig {
    /// `pay AMOUNT avatar WHO` as a command of a handler.
    fn handler_pays(&mut self, amount: u32, who: &str) -> Receiver<Response> {
        let (reply, answer) = mpsc::channel();
        let request = Request::Pay {
            amount,
            payee: PayTo::Avatar(who.to_string()),
            description: None,
        };
        self.commands
            .money_command(handler(), Interface::Handler, request, reply, Some(&mut self.grid), self.now);
        answer
    }

    /// The grid has named these avatars, as for an earlier command.
    fn knows(&mut self, known: &[(Uuid, &str)]) {
        for (id, _) in known {
            self.commands.ask_name(*id);
        }
        let found: Vec<(Uuid, Names)> = known.iter().map(|(id, name)| (*id, names(name, ""))).collect();
        self.named(&found, &[]);
        self.commands.take_name_lookups();
    }

    /// A pass of the main loop.
    fn pass(&mut self) {
        self.commands.money_due(Some(&mut self.grid), self.now);
    }
}

#[test]
fn a_handlers_payment_waits_and_is_paid() {
    // "Waits and is paid" of "A handler's payment waits its turn".
    let mut rig = Rig::new(config());
    let first = rig.paid_jane(10);
    rig.commands.take_name_lookups();
    let tips = rig.handler_pays(5, &john().to_string());
    waiting(&tips);
    rig.pass();
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.commands.take_name_lookups(), Vec::<Uuid>::new());
    rig.confirm(jane(), 10, 990);
    ok(&first);
    // In the pass after the report that answered the first.
    assert_eq!(rig.commands.take_name_lookups(), Vec::<Uuid>::new());
    rig.pass();
    assert_eq!(rig.commands.take_name_lookups(), [john()]);
    rig.named(&[(john(), names("John Roe", ""))], &[]);
    assert_eq!(rig.calls(), [Call::Pay(john(), 5, TRANSACTION_GIFT, String::new())]);
    rig.confirm(john(), 5, 985);
    assert!(ok(&tips).contains("L$5"));
}

#[test]
fn two_at_once_from_the_operator() {
    // "Two at once" of "One payment at a time".
    let mut rig = Rig::new(config());
    let _first = rig.paid_jane(10);
    let second = rig.pay_avatar(10, &john().to_string());
    assert!(error(&second).contains("under way"));
    rig.pass();
    assert_eq!(rig.calls(), []);
}

#[test]
fn the_operators_payment_while_a_handlers_waits() {
    let mut rig = Rig::new(config());
    let first = rig.paid_jane(10);
    let tips = rig.handler_pays(5, &john().to_string());
    let operator = rig.pay_avatar(10, "John Roe");
    assert!(error(&operator).contains("under way"));
    rig.confirm(jane(), 10, 990);
    ok(&first);
    // Between the report and the next pass, only the handler's waits:
    // the operator's is refused all the same.
    let operator = rig.pay_avatar(10, "John Roe");
    assert!(error(&operator).contains("under way"));
    rig.pass();
    rig.named(&[(john(), names("John Roe", ""))], &[]);
    assert_eq!(rig.calls(), [Call::Pay(john(), 5, TRANSACTION_GIFT, String::new())]);
    waiting(&tips);
}

#[test]
fn checked_when_its_turn_comes() {
    let run = |confirmed: bool| {
        let mut rig = Rig::new(config());
        rig.knows(&[(john(), "John Roe")]);
        let early = rig.paid_jane(900);
        rig.confirm(jane(), 900, 100);
        ok(&early);
        rig.report(5000, true, "", None);
        let first = rig.paid_jane(100);
        let tips = rig.handler_pays(50, &john().to_string());
        match confirmed {
            true => rig.confirm(jane(), 100, 4900),
            false => rig.report(5000, false, "Insufficient funds", Some(gift(rig.grid.own, jane(), 100))),
        }
        let _ = first.try_recv();
        rig.pass();
        (rig, tips)
    };
    let (mut rig, tips) = run(true);
    let reason = error(&tips);
    assert!(reason.contains("L$0"), "{reason}");
    assert_eq!(rig.calls(), []);
    let (mut rig, tips) = run(false);
    assert_eq!(rig.calls(), [Call::Pay(john(), 50, TRANSACTION_GIFT, String::new())]);
    waiting(&tips);
}

#[test]
fn in_the_order_they_arrived() {
    let mut rig = Rig::new(config());
    rig.knows(&[(john(), "John Roe"), (id(0x73), "Ann Other")]);
    let under_way = rig.paid_jane(10);
    let first = rig.handler_pays(5, &john().to_string());
    let second = rig.handler_pays(6, &id(0x73).to_string());
    rig.confirm(jane(), 10, 990);
    ok(&under_way);
    rig.pass();
    assert_eq!(rig.calls(), [Call::Pay(john(), 5, TRANSACTION_GIFT, String::new())]);
    waiting(&second);
    rig.pass();
    assert_eq!(rig.calls(), []);
    rig.confirm(john(), 5, 985);
    ok(&first);
    rig.pass();
    assert_eq!(rig.calls(), [Call::Pay(id(0x73), 6, TRANSACTION_GIFT, String::new())]);
}

#[test]
fn waiting_through_a_payment_that_is_not_confirmed() {
    let mut rig = Rig::new(config());
    rig.knows(&[(john(), "John Roe")]);
    let first = rig.paid_jane(10);
    rig.wait(Duration::from_secs(2));
    let tips = rig.handler_pays(5, &john().to_string());
    // The main loop wakes no later than the confirm limit of the one
    // under way.
    assert_eq!(
        rig.commands.money_deadline(),
        Some(rig.now + CONFIRM_LIMIT - Duration::from_secs(2))
    );
    rig.wait(CONFIRM_LIMIT - Duration::from_secs(2) - Duration::from_millis(1));
    assert_eq!(rig.calls(), []);
    rig.wait(Duration::from_millis(1));
    assert!(error(&first).contains("was sent"));
    assert_eq!(rig.calls(), [Call::Pay(john(), 5, TRANSACTION_GIFT, String::new())]);
    waiting(&tips);
}

#[test]
fn kicked_while_a_handlers_payment_waits() {
    let mut rig = Rig::new(config());
    let first = rig.paid_jane(10);
    let tips = rig.handler_pays(5, &john().to_string());
    rig.commands.session_lost();
    assert!(error(&first).contains("session was lost"));
    assert_eq!(error(&tips), NOT_CONNECTED);
    rig.pass();
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.commands.take_records().len(), 1);
}

#[test]
fn a_handlers_payment_that_waits_without_a_region() {
    let mut rig = Rig::new(config());
    let first = rig.paid_jane(10);
    let tips = rig.handler_pays(5, &john().to_string());
    rig.confirm(jane(), 10, 990);
    ok(&first);
    rig.commands.money_due::<FakeGrid>(None, rig.now);
    assert_eq!(error(&tips), NOT_CONNECTED);
    // Nor when the simulator says the avatar is not in a region.
    let first = rig.paid_jane(10);
    let tips = rig.handler_pays(5, &john().to_string());
    rig.confirm(jane(), 10, 980);
    ok(&first);
    rig.grid.offline = true;
    rig.pass();
    assert_eq!(error(&tips), NOT_CONNECTED);
    assert_eq!(rig.calls(), []);
}

#[test]
fn stopped_while_a_handlers_payment_waits() {
    let mut rig = Rig::new(config());
    let first = rig.paid_jane(10);
    let tips = rig.handler_pays(5, &john().to_string());
    rig.commands.money_stop();
    assert!(error(&first).contains("stopped"));
    // Dropped: its reply with it.
    assert_eq!(tips.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    let records = rig.commands.take_records();
    assert_eq!(records.len(), 1);
    assert_eq!((records[0].kind, records[0].party), (Kind::Unconfirmed, Some(jane())));
    rig.pass();
    assert_eq!(rig.calls(), []);
}

#[test]
fn a_handlers_payment_in_the_operator_log() {
    // "A handler's payment" of "Payments appear in the operator log".
    let mut rig = Rig::new(config());
    rig.knows(&[(jane(), "Jane Doe")]);
    let answer = rig.handler_pays(50, &jane().to_string());
    rig.confirm(jane(), 50, 950);
    ok(&answer);
    let told = rig.commands.take_told();
    let who = format!("Jane Doe <{}>", jane());
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[0].starts_with(&format!("handler: pay L$50 to {who}: sent")), "{told:?}");
    assert_eq!(told[1], format!("handler: pay L$50 to {who}: made, balance L$950"));
    // Failed and not confirmed are the handler's too.
    let answer = rig.handler_pays(50, &jane().to_string());
    rig.report(950, false, "Insufficient funds", Some(gift(rig.grid.own, jane(), 50)));
    error(&answer);
    let answer = rig.handler_pays(50, &jane().to_string());
    rig.wait(CONFIRM_LIMIT);
    error(&answer);
    let told = rig.commands.take_told();
    assert!(
        told[1].starts_with(&format!("handler: pay L$50 to {who}: failed: Insufficient funds")),
        "{told:?}"
    );
    assert!(
        told[3].starts_with(&format!("handler: pay L$50 to {who}: not confirmed")),
        "{told:?}"
    );
}

#[test]
fn a_handlers_payment_refused_leaves_no_line_of_the_commands() {
    let mut rig = Rig::new(PaymentsConfig {
        limit: Some(20),
        ..config()
    });
    rig.knows(&[(jane(), "Jane Doe")]);
    let answer = rig.handler_pays(50, &jane().to_string());
    assert!(error(&answer).contains("L$20"));
    // Nor one that waited and was refused when its turn came.
    let first = rig.paid_jane(10);
    let tips = rig.handler_pays(50, &jane().to_string());
    rig.confirm(jane(), 10, 990);
    ok(&first);
    rig.pass();
    assert!(error(&tips).contains("L$10"));
    let told = rig.commands.take_told();
    assert!(told.iter().all(|line| !line.contains("refused")), "{told:?}");
}

// ------------------------------------------------- whose payment a record is

#[test]
fn every_record_says_whose_payment_it_was() {
    use crate::events::SentBy;
    for (origin, via, by) in [
        (Origin::Operator, Interface::Ctl, SentBy::Operator),
        (handler(), Interface::Handler, SentBy::Handler),
    ] {
        let mut rig = Rig::new(config());
        rig.knows(&[(jane(), "Jane Doe")]);
        let pay = |rig: &mut Rig| {
            let (reply, answer) = mpsc::channel();
            let request = Request::Pay {
                amount: 10,
                payee: PayTo::Avatar(jane().to_string()),
                description: None,
            };
            rig.commands
                .money_command(origin, via, request, reply, Some(&mut rig.grid), rig.now);
            answer
        };
        let _confirmed = pay(&mut rig);
        rig.confirm(jane(), 10, 990);
        let _failed = pay(&mut rig);
        rig.report(990, false, "no", Some(gift(rig.grid.own, jane(), 10)));
        let _unconfirmed = pay(&mut rig);
        rig.wait(CONFIRM_LIMIT);
        let records = rig.commands.take_transactions();
        let kinds: Vec<(Kind, Option<SentBy>)> = records.iter().map(|(tx, by)| (tx.kind, *by)).collect();
        assert_eq!(
            kinds,
            [(Kind::Paid, Some(by)), (Kind::Failed, Some(by)), (Kind::Unconfirmed, Some(by))]
        );
        // The late confirmation and money that came in are no payment of
        // the bot's.
        rig.confirm(jane(), 10, 980);
        rig.report(1030, true, "Jane Doe paid you L$50.", Some(gift(jane(), rig.grid.own, 50)));
        let records = rig.commands.take_transactions();
        let kinds: Vec<(Kind, Option<SentBy>)> = records.iter().map(|(tx, by)| (tx.kind, *by)).collect();
        assert_eq!(kinds, [(Kind::Spent, None), (Kind::Received, None)]);
    }
}

#[test]
fn nothing_to_pay_is_refused_by_the_command() {
    // Scenario "Nothing to pay" of "The amount of an action's payment":
    // a handler's value may be 0, which the command refuses.
    let mut rig = Rig::new(config());
    let answer = rig.handler_pays(0, &jane().to_string());
    let reason = error(&answer);
    assert!(reason.contains("\"0\""), "{reason}");
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.commands.take_name_lookups(), Vec::<Uuid>::new());
}
