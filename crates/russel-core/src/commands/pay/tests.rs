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

// ------------------------------------------- each wait and how it ends
//
// What a payment command waits for, one wait at a time, and each way
// the wait can end: the answer, the line of the operator log, the
// record, what is left of the limit, what the grid was asked, and that
// nothing is left waiting.

impl Rig {
    /// Nothing waits any more: the main loop has nothing to wake for.
    fn settled(&self) {
        assert_eq!(self.commands.next_deadline(), None);
    }

    /// A `prices` of `object` as a command of the operator.
    fn prices_of(&mut self, object: Uuid) -> Receiver<Response> {
        prices(self, object)
    }

    /// `payees` as a command of the operator.
    fn payees(&mut self) -> Receiver<Response> {
        self.run(Interface::Ctl, Request::Payees)
    }
}

/// One way a wait ends, by its name: what makes it end, and the refusal
/// it gives; `EndAt` is given the object or the query too.
type End = (&'static str, fn(&mut Rig), String);
type EndAt = (&'static str, fn(&mut Rig, Uuid), String);
/// One way a payment sent goes unconfirmed, and why.
type Unconfirmed = (&'static str, fn(&mut Rig), &'static str);

/// The same for a `prices`, with whether its object is known at once.
type PricesEnd = (&'static str, bool, fn(&mut Rig, Uuid), String);

/// The line of a command refused after it waited.
fn refused_line(what: &str, reason: &str) -> String {
    format!("ctl: {what} refused: {reason}")
}

#[test]
fn the_search_for_a_payees_name_and_its_ends() {
    // Found.
    let mut rig = Rig::new(config());
    let answer = rig.pay_avatar(10, "Jane Doe");
    let query = find(&mut rig);
    rig.found(query, &[(jane(), "Jane Doe".into())]);
    assert_eq!(rig.calls(), [Call::Pay(jane(), 10, TRANSACTION_GIFT, String::new())]);
    assert_eq!(rig.left(), "L$990");
    rig.confirm(jane(), 10, 990);
    assert!(ok(&answer).contains(&format!("Jane Doe <{}>", jane())));
    let who = format!("Jane Doe <{}>", jane());
    let told = rig.commands.take_told();
    assert!(told[0].starts_with(&format!("ctl: pay L$10 to {who}: sent")), "{told:?}");
    assert_eq!(told[1], format!("ctl: pay L$10 to {who}: made, balance L$990"));
    assert_eq!(rig.commands.take_records()[0].kind, Kind::Paid);
    rig.settled();

    // Nobody, failed, not answered, the session lost, the bot stopped:
    // each refused, nothing paid, nothing recorded.
    let ends: [EndAt; 5] = [
        (
            "nobody",
            |rig, query| rig.found(query, &[]),
            "the grid knows no avatar named \"Jane Doe\"".to_string(),
        ),
        (
            "failed",
            |rig, query| rig.commands.lookup_failed(query, "the search broke"),
            "the lookup of \"Jane Doe\" failed: the search broke".to_string(),
        ),
        (
            "not answered",
            |rig, _| {
                rig.wait(LOOKUP_LIMIT - Duration::from_millis(1));
                assert!(rig.commands.take_told().is_empty());
                rig.wait(Duration::from_millis(1));
            },
            format!(
                "the grid did not answer the lookup of \"Jane Doe\" within {} s",
                LOOKUP_LIMIT.as_secs()
            ),
        ),
        ("lost", |rig, _| rig.commands.session_lost(), NOT_CONNECTED.to_string()),
        ("stopped", |rig, _| rig.commands.money_stop(), "the bot is stopping".to_string()),
    ];
    for (how, end, reason) in ends {
        let mut rig = Rig::new(config());
        let answer = rig.pay_avatar(10, "Jane Doe");
        let query = find(&mut rig);
        waiting(&answer);
        end(&mut rig, query);
        assert_eq!(error(&answer), reason, "{how}");
        assert_eq!(
            rig.commands.take_told(),
            [refused_line("pay L$10 to \"Jane Doe\"", &reason)],
            "{how}"
        );
        assert_eq!(rig.calls(), [], "{how}");
        assert_eq!(rig.commands.take_records(), [], "{how}");
        assert_eq!(rig.left(), "L$1000", "{how}");
        rig.settled();
        // The answer of the search that comes after all is nobody's.
        rig.found(query, &[(jane(), "Jane Doe".into())]);
        rig.pass();
        assert_eq!(rig.calls(), [], "{how}");
    }
}

#[test]
fn the_grids_word_on_a_payee_given_by_uuid_and_its_ends() {
    // Named: covered by `by_uuid_the_answer_names_her`; here the rest.
    let ends: [End; 4] = [
        (
            "no avatar",
            |rig| rig.named(&[], &[john()]),
            format!(
                "the grid knows no avatar by the UUID {}; an object is paid with `pay AMOUNT object UUID`",
                john()
            ),
        ),
        (
            "failed",
            |rig| rig.commands.names_failed(&[john()], Some(&mut rig.grid), rig.now),
            format!("the grid could not say whether {} is an avatar; try again", john()),
        ),
        (
            "not said",
            |rig| rig.wait(NAME_LIMIT),
            format!(
                "the grid has not said within {} s whether it knows an avatar {}",
                NAME_LIMIT.as_secs(),
                john()
            ),
        ),
        ("lost", |rig| rig.commands.session_lost(), NOT_CONNECTED.to_string()),
    ];
    for (how, end, reason) in ends {
        let mut rig = Rig::new(config());
        let answer = rig.pay_avatar(10, &john().to_string());
        assert_eq!(rig.commands.take_name_lookups(), [john()], "{how}");
        waiting(&answer);
        end(&mut rig);
        assert_eq!(error(&answer), reason, "{how}");
        assert_eq!(
            rig.commands.take_told(),
            [refused_line(&format!("pay L$10 to {}", john()), &reason)],
            "{how}"
        );
        assert_eq!(rig.calls(), [], "{how}");
        assert_eq!(rig.commands.take_records(), [], "{how}");
        assert_eq!(rig.left(), "L$1000", "{how}");
        rig.settled();
    }
}

#[test]
fn the_description_of_an_object_and_its_ends() {
    let late = id(0xED);
    // Takes money: asked what it offers and whose it is.
    let mut rig = Rig::new(config());
    let answer = rig.pay(10, PayTo::Object(late));
    assert_eq!(rig.calls(), [Call::LookFor(late)]);
    rig.grid.money.push((late, late, true));
    rig.commands.described(late, Some(&mut rig.grid), rig.now);
    assert_eq!(rig.calls(), [Call::PayPrice(late), Call::OwnerOf(late)]);
    waiting(&answer);
    assert_eq!(rig.commands.money_deadline(), Some(rig.now + OFFER_LIMIT));

    let unknown = format!("the object {late} is not known to the bot");
    let ends: [EndAt; 4] = [
        (
            "takes none",
            |rig, late| {
                rig.grid.money.push((late, late, false));
                rig.commands.described(late, Some(&mut rig.grid), rig.now);
            },
            format!("the object {late} does not take money"),
        ),
        (
            "never described",
            |rig, late| rig.commands.not_described(late, Some(&mut rig.grid), rig.now),
            format!("object {late} is not known to the bot"),
        ),
        (
            "not ended in time",
            |rig, _| {
                rig.wait(OFFER_LIMIT + Duration::from_secs(1) - Duration::from_millis(1));
                assert!(rig.commands.take_told().is_empty());
                rig.wait(Duration::from_millis(1));
            },
            unknown,
        ),
        ("lost", |rig, _| rig.commands.session_lost(), NOT_CONNECTED.to_string()),
    ];
    for (how, end, reason) in ends {
        let mut rig = Rig::new(config());
        let answer = rig.pay(10, PayTo::Object(late));
        assert_eq!(rig.calls(), [Call::LookFor(late)], "{how}");
        end(&mut rig, late);
        assert_eq!(error(&answer), reason, "{how}");
        assert_eq!(
            rig.commands.take_told(),
            [refused_line(&format!("pay L$10 to the object {late}"), &reason)],
            "{how}"
        );
        assert_eq!(rig.calls(), [], "{how}");
        assert_eq!(rig.left(), "L$1000", "{how}");
        rig.settled();
    }
}

#[test]
fn what_an_object_offers_and_whose_it_is_and_its_ends() {
    // The offer first, or the owner first: either way paid once both and
    // the owner's name are in.
    for offer_first in [true, false] {
        let mut rig = Rig::new(config());
        let answer = rig.pay(10, PayTo::Object(jar()));
        rig.calls();
        let price = |rig: &mut Rig| rig.commands.pay_price(jar(), -2, &[-2; 4], Some(&mut rig.grid), rig.now);
        let owner = |rig: &mut Rig| {
            rig.commands
                .pay_owner(jar(), jane(), Uuid::nil(), Some("Tip Jar"), Some(&mut rig.grid), rig.now)
        };
        match offer_first {
            true => price(&mut rig),
            false => owner(&mut rig),
        }
        assert_eq!(rig.commands.take_name_lookups(), Vec::<Uuid>::new());
        waiting(&answer);
        match offer_first {
            true => owner(&mut rig),
            false => price(&mut rig),
        }
        assert_eq!(rig.commands.take_name_lookups(), [jane()]);
        rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
        assert_eq!(rig.calls(), [Call::Pay(jar(), 10, TRANSACTION_PAY_OBJECT, "Tip Jar".into())]);
        waiting(&answer);
    }
    // Not said in time: the words name what had come by then.
    let reason = format!(
        "the simulator did not say within {} s what the object {} offers and whose it is",
        OFFER_LIMIT.as_secs(),
        jar()
    );
    let mut rig = Rig::new(config());
    let answer = rig.pay(10, PayTo::Object(jar()));
    rig.commands
        .pay_owner(jar(), jane(), Uuid::nil(), Some("Tip Jar"), Some(&mut rig.grid), rig.now);
    rig.wait(OFFER_LIMIT);
    assert_eq!(error(&answer), reason);
    assert_eq!(
        rig.commands.take_told(),
        [refused_line(&format!("pay L$10 to Tip Jar <{}> of {}", jar(), jane()), &reason)]
    );
    assert_eq!(rig.left(), "L$1000");
    rig.settled();
    // The session lost.
    let mut rig = Rig::new(config());
    let answer = rig.pay(10, PayTo::Object(jar()));
    rig.commands.pay_price(jar(), -2, &[-2; 4], Some(&mut rig.grid), rig.now);
    rig.commands.session_lost();
    assert_eq!(error(&answer), NOT_CONNECTED);
    assert_eq!(
        rig.commands.take_told(),
        [refused_line(&format!("pay L$10 to the object {}", jar()), NOT_CONNECTED)]
    );
    rig.settled();
}

#[test]
fn the_name_of_an_objects_owner_and_its_ends() {
    // Given.
    let mut rig = Rig::new(config());
    let answer = rig.pay(10, PayTo::Object(jar()));
    rig.calls();
    rig.describe(jar(), -2, &[-2; 4], jane(), "Tip Jar");
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    assert_eq!(rig.calls(), [Call::Pay(jar(), 10, TRANSACTION_PAY_OBJECT, "Tip Jar".into())]);
    let info = TransactionInfo {
        kind: TRANSACTION_PAY_OBJECT,
        ..gift(rig.grid.own, jane(), 10)
    };
    rig.report(990, true, "You paid Tip Jar.", Some(info));
    assert!(ok(&answer).contains(&format!("Tip Jar <{}> of Jane Doe <{}>", jar(), jane())));
    assert_eq!(rig.commands.take_records()[0].avatar_name, "Jane Doe");
    rig.settled();
    // Failed, or not given in time: paid without it where no list needs it.
    for failed in [true, false] {
        let mut rig = Rig::new(config());
        let answer = rig.pay(10, PayTo::Object(jar()));
        rig.calls();
        rig.describe(jar(), -2, &[-2; 4], jane(), "Tip Jar");
        assert_eq!(rig.commands.take_name_lookups(), [jane()]);
        match failed {
            true => rig.commands.names_failed(&[jane()], Some(&mut rig.grid), rig.now),
            false => {
                rig.wait(NAME_LIMIT - Duration::from_millis(1));
                assert_eq!(rig.calls(), []);
                rig.wait(Duration::from_millis(1));
            }
        }
        assert_eq!(rig.calls(), [Call::Pay(jar(), 10, TRANSACTION_PAY_OBJECT, "Tip Jar".into())]);
        let told = rig.commands.take_told();
        assert!(
            told[0].starts_with(&format!("ctl: pay L$10 to Tip Jar <{}> of {}: sent", jar(), jane())),
            "{told:?}"
        );
        assert_eq!(rig.left(), "L$990");
        rig.wait(CONFIRM_LIMIT);
        error(&answer);
        let record = &rig.commands.take_records()[0];
        assert_eq!((record.kind, record.avatar_name.as_str()), (Kind::Unconfirmed, ""));
        rig.settled();
    }
    // A list needs it: refused, and nothing counts.
    let mut rig = Rig::new(PaymentsConfig {
        whitelist: Some(vec![entry("Jane Doe")]),
        ..config()
    });
    let answer = rig.pay(10, PayTo::Object(jar()));
    rig.calls();
    rig.describe(jar(), -2, &[-2; 4], jane(), "Tip Jar");
    rig.commands.names_failed(&[jane()], Some(&mut rig.grid), rig.now);
    let reason = error(&answer);
    assert!(reason.contains("could not be checked"), "{reason}");
    assert_eq!(
        rig.commands.take_told(),
        [refused_line(&format!("pay L$10 to Tip Jar <{}> of {}", jar(), jane()), &reason)]
    );
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.left(), "L$1000");
    rig.settled();
}

#[test]
fn a_payment_sent_and_its_ends() {
    let who = format!("Jane Doe <{}>", jane());
    // Made.
    let mut rig = Rig::new(config());
    let answer = rig.paid_jane(10);
    assert_eq!(rig.commands.money_deadline(), Some(rig.now + CONFIRM_LIMIT));
    rig.commands.take_told();
    rig.confirm(jane(), 10, 990);
    assert_eq!(ok(&answer), format!("paid L$10 to {who}; the balance is L$990"));
    assert_eq!(rig.commands.take_told(), [format!("ctl: pay L$10 to {who}: made, balance L$990")]);
    let record = &rig.commands.take_records()[0];
    assert_eq!((record.kind, record.counted), (Kind::Paid, 10));
    assert_eq!(rig.left(), "L$990");
    rig.settled();
    // Refused by the grid.
    let mut rig = Rig::new(config());
    let answer = rig.paid_jane(10);
    rig.commands.take_told();
    rig.report(1000, false, "", Some(gift(rig.grid.own, jane(), 10)));
    assert_eq!(
        error(&answer),
        format!("the grid refused the payment of L$10 to {who}: the grid gave no reason")
    );
    assert_eq!(
        rig.commands.take_told(),
        [format!("ctl: pay L$10 to {who}: failed: the grid gave no reason")]
    );
    assert_eq!(rig.commands.take_records()[0].kind, Kind::Failed);
    assert_eq!(rig.left(), "L$1000");
    rig.settled();
    // Not reported in time, the session lost, the bot stopped: answered
    // as not confirmed, recorded so, and counted.
    let ends: [Unconfirmed; 3] = [
        (
            "not reported",
            |rig| rig.wait(CONFIRM_LIMIT),
            "the grid has not confirmed it within 15 s",
        ),
        (
            "lost",
            |rig| rig.commands.session_lost(),
            "the session was lost before the grid confirmed it",
        ),
        (
            "stopped",
            |rig| rig.commands.money_stop(),
            "the bot stopped before the grid confirmed it",
        ),
    ];
    for (how, end, why) in ends {
        let mut rig = Rig::new(config());
        let answer = rig.paid_jane(10);
        rig.commands.take_told();
        end(&mut rig);
        assert_eq!(
            error(&answer),
            format!(
                "the payment of L$10 to {who} was sent, but {why}; it counts as paid. \
                 Check the balance with `status` before paying again"
            ),
            "{how}"
        );
        assert_eq!(
            rig.commands.take_told(),
            [format!("ctl: pay L$10 to {who}: not confirmed: {why}")],
            "{how}"
        );
        let record = &rig.commands.take_records()[0];
        assert_eq!((record.kind, record.counted), (Kind::Unconfirmed, 10), "{how}");
        assert_eq!(rig.left(), "L$990", "{how}");
        assert_eq!(rig.calls(), [], "{how}");
        rig.settled();
    }
}

#[test]
fn prices_at_each_wait_and_its_ends() {
    let late = id(0xED);
    // Known at once and named: answered once the owner's name is in.
    let mut rig = Rig::new(config());
    let answer = rig.prices_of(jar());
    assert_eq!(rig.calls(), [Call::PayPrice(jar()), Call::OwnerOf(jar())]);
    rig.describe(jar(), -2, &[-2; 4], jane(), "Tip Jar");
    waiting(&answer);
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    assert!(ok(&answer).contains("owner: Jane Doe"));
    assert_eq!(
        rig.commands.take_told(),
        [format!("ctl: prices of Tip Jar <{}> of Jane Doe <{}>", jar(), jane())]
    );
    rig.settled();
    // The owner's name failed: answered with the UUID.
    let mut rig = Rig::new(config());
    let answer = rig.prices_of(jar());
    rig.describe(jar(), -2, &[-2; 4], jane(), "Tip Jar");
    rig.commands.names_failed(&[jane()], Some(&mut rig.grid), rig.now);
    assert!(ok(&answer).contains(&format!("owner: {}", jane())));
    rig.settled();
    // Looked for, then described as taking money.
    let mut rig = Rig::new(config());
    let answer = rig.prices_of(late);
    assert_eq!(rig.calls(), [Call::LookFor(late)]);
    rig.grid.money.push((late, late, true));
    rig.commands.described(late, Some(&mut rig.grid), rig.now);
    assert_eq!(rig.calls(), [Call::PayPrice(late), Call::OwnerOf(late)]);
    waiting(&answer);

    // The ends of the look and of the question.
    let ends: [PricesEnd; 6] = [
        (
            "takes none",
            false,
            |rig, late| {
                rig.grid.money.push((late, late, false));
                rig.commands.described(late, Some(&mut rig.grid), rig.now);
            },
            format!("the object {late} does not take money"),
        ),
        (
            "never described",
            false,
            |rig, late| rig.commands.not_described(late, Some(&mut rig.grid), rig.now),
            format!("object {late} is not known to the bot"),
        ),
        (
            "look not ended",
            false,
            |rig, _| rig.wait(OFFER_LIMIT + Duration::from_secs(1)),
            format!("the object {late} is not known to the bot"),
        ),
        (
            "lost while looking",
            false,
            |rig, _| rig.commands.session_lost(),
            NOT_CONNECTED.to_string(),
        ),
        (
            "not said",
            true,
            |rig, _| rig.wait(OFFER_LIMIT),
            format!(
                "the simulator did not say within {} s what the object {late} offers and whose it is",
                OFFER_LIMIT.as_secs()
            ),
        ),
        (
            "lost while asking",
            true,
            |rig, _| rig.commands.session_lost(),
            NOT_CONNECTED.to_string(),
        ),
    ];
    for (how, known, end, reason) in ends {
        let mut rig = Rig::new(config());
        if known {
            rig.grid.money.push((late, late, true));
        }
        let answer = rig.prices_of(late);
        rig.calls();
        end(&mut rig, late);
        assert_eq!(error(&answer), reason, "{how}");
        assert_eq!(
            rig.commands.take_told(),
            [refused_line(&format!("prices of the object {late}"), &reason)],
            "{how}"
        );
        assert_eq!(rig.calls(), [], "{how}");
        rig.settled();
    }
}

#[test]
fn payees_at_their_wait_and_its_ends() {
    let lists = || PaymentsConfig {
        whitelist: Some(vec![Entry::Id(jane()), Entry::Id(john())]),
        ..config()
    };
    // Nothing missing: answered in the call that gave it.
    let mut rig = Rig::new(lists());
    rig.knows(&[(jane(), "Jane Doe"), (john(), "John Roe")]);
    let answer = rig.payees();
    assert_eq!(
        ok(&answer),
        format!("{}\tJane Doe\twhitelist\n{}\tJohn Roe\twhitelist", jane(), john())
    );
    assert_eq!(rig.commands.take_told(), ["ctl: payees: listed 2"]);
    rig.settled();
    // The names in, some of them failed.
    let mut rig = Rig::new(lists());
    let answer = rig.payees();
    assert_eq!(rig.commands.take_name_lookups(), [jane(), john()]);
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    waiting(&answer);
    rig.commands.names_failed(&[john()], Some(&mut rig.grid), rig.now);
    assert_eq!(ok(&answer), format!("{}\tJane Doe\twhitelist", jane()));
    assert_eq!(rig.commands.take_told(), ["ctl: payees: listed 1"]);
    rig.settled();
    // Not in within the time.
    let mut rig = Rig::new(lists());
    let answer = rig.payees();
    rig.wait(NAME_LIMIT - Duration::from_millis(1));
    waiting(&answer);
    rig.wait(Duration::from_millis(1));
    assert_eq!(ok(&answer), "");
    assert_eq!(rig.commands.take_told(), ["ctl: payees: listed 0"]);
    rig.settled();
    // The session lost.
    let mut rig = Rig::new(lists());
    let answer = rig.payees();
    rig.commands.session_lost();
    assert_eq!(error(&answer), NOT_CONNECTED);
    assert_eq!(rig.commands.take_told(), [format!("ctl: payees refused: {NOT_CONNECTED}")]);
    rig.settled();
}

// ---------------------------------------- the pass a command goes on in

#[test]
fn a_name_another_command_found_first_is_taken_in_the_next_pass() {
    let mut rig = Rig::new(config());
    let answer = rig.pay_avatar(10, "Jane Doe");
    let ours = find(&mut rig);
    // An `im` to her searches too, and its search is answered first.
    let (reply, _im) = mpsc::channel();
    let im = Request::Im {
        to: "Jane Doe".into(),
        text: "hi".into(),
        kind: ImType::Default,
    };
    rig.commands.handle(im, reply, Some(&mut rig.grid), rig.now);
    let theirs = find(&mut rig);
    assert_ne!(ours, theirs);
    rig.found(theirs, &[(jane(), "Jane Doe".into())]);
    assert_eq!(rig.calls(), [Call::Im(jane(), "hi".into())]);
    waiting(&answer);
    // In the next pass.
    rig.pass();
    assert_eq!(rig.calls(), [Call::Pay(jane(), 10, TRANSACTION_GIFT, String::new())]);
    // The answer to its own search is nobody's now.
    rig.found(ours, &[]);
    waiting(&answer);
    assert_eq!(rig.calls(), []);
    rig.confirm(jane(), 10, 990);
    ok(&answer);
    rig.settled();
}

#[test]
fn an_object_known_without_the_look_ending_is_taken_in_the_next_pass() {
    let late = id(0xED);
    let mut rig = Rig::new(config());
    let paying = rig.pay(10, PayTo::Object(late));
    let asking = rig.prices_of(late);
    assert_eq!(rig.calls(), [Call::LookFor(late), Call::LookFor(late)]);
    // The bot comes to know it, and nobody says the look has ended.
    rig.grid.money.push((late, late, true));
    waiting(&paying);
    waiting(&asking);
    assert_eq!(rig.calls(), []);
    rig.pass();
    assert_eq!(
        rig.calls(),
        [Call::PayPrice(late), Call::OwnerOf(late), Call::PayPrice(late), Call::OwnerOf(late)]
    );
}

#[test]
fn a_pass_without_a_grid_refuses_what_waits_and_keeps_what_was_sent() {
    let late = id(0xED);
    // A payment sent, a `prices` that looks.
    let mut rig = Rig::new(config());
    let sent = rig.paid_jane(10);
    let asking = rig.prices_of(late);
    rig.commands.take_told();
    rig.commands.money_due::<FakeGrid>(None, rig.now);
    assert_eq!(error(&asking), NOT_CONNECTED);
    assert_eq!(
        rig.commands.take_told(),
        [refused_line(&format!("prices of the object {late}"), NOT_CONNECTED)]
    );
    waiting(&sent);
    rig.confirm(jane(), 10, 990);
    ok(&sent);
    rig.commands.take_told();
    // A payment that waits for the grid's word on its payee.
    let answer = rig.pay_avatar(10, &john().to_string());
    rig.commands.money_due::<FakeGrid>(None, rig.now);
    assert_eq!(error(&answer), NOT_CONNECTED);
    assert_eq!(
        rig.commands.take_told(),
        [refused_line(&format!("pay L$10 to {}", john()), NOT_CONNECTED)]
    );
    rig.settled();
}

// ------------------------------------------------- the order of one call

/// A `prices` of the tip jar, then a payment to it, a handler's payment
/// that waits, and a `payees` that waits for John's name; all their
/// answers come on one channel, in the order they are given.
struct Four {
    rig: Rig,
    answers: Receiver<Response>,
}

fn four(jane_known: bool) -> Four {
    let mut rig = Rig::new(PaymentsConfig {
        unlimited: vec![Entry::Id(john())],
        ..config()
    });
    if jane_known {
        rig.knows(&[(jane(), "Jane Doe")]);
    }
    let (reply, answers) = mpsc::channel();
    rig.commands.money_command(
        Origin::Operator,
        Interface::Ctl,
        Request::Prices(jar().to_string()),
        reply.clone(),
        Some(&mut rig.grid),
        rig.now,
    );
    let pay = Request::Pay {
        amount: 10,
        payee: PayTo::Object(jar()),
        description: None,
    };
    rig.commands
        .money_command(Origin::Operator, Interface::Ctl, pay, reply.clone(), Some(&mut rig.grid), rig.now);
    let tip = Request::Pay {
        amount: 5,
        payee: PayTo::Avatar(id(0x73).to_string()),
        description: None,
    };
    rig.commands
        .money_command(handler(), Interface::Handler, tip, reply.clone(), Some(&mut rig.grid), rig.now);
    rig.commands.money_command(
        Origin::Operator,
        Interface::Ctl,
        Request::Payees,
        reply,
        Some(&mut rig.grid),
        rig.now,
    );
    assert_eq!(
        rig.calls(),
        [
            Call::PayPrice(jar()),
            Call::OwnerOf(jar()),
            Call::PayPrice(jar()),
            Call::OwnerOf(jar())
        ]
    );
    assert_eq!(rig.commands.take_name_lookups(), [john()]);
    rig.commands.pay_price(jar(), -2, &[-2; 4], Some(&mut rig.grid), rig.now);
    assert!(rig.commands.take_told().is_empty());
    Four { rig, answers }
}

impl Four {
    fn answers(&self) -> Vec<Response> {
        self.answers.try_iter().collect()
    }
}

#[test]
fn one_report_of_the_owner_answers_in_the_order_of_the_sweep() {
    let mut four = four(true);
    let rig = &mut four.rig;
    rig.commands
        .pay_owner(jar(), jane(), Uuid::nil(), Some("Tip Jar"), Some(&mut rig.grid), rig.now);
    let words = format!("Tip Jar <{}> of Jane Doe <{}>", jar(), jane());
    let told = rig.commands.take_told();
    assert_eq!(told.len(), 2, "{told:?}");
    // The payment first, though the `prices` was given before it.
    assert!(told[0].starts_with(&format!("ctl: pay L$10 to {words}: sent")), "{told:?}");
    assert_eq!(told[1], format!("ctl: prices of {words}"));
    assert_eq!(rig.calls(), [Call::Pay(jar(), 10, TRANSACTION_PAY_OBJECT, "Tip Jar".into())]);
    let answers = four.answers();
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert!(matches!(&answers[0], Response::Ok(Some(text)) if text.starts_with("object: Tip Jar")));
}

#[test]
fn one_answer_of_the_name_service_answers_in_the_order_of_the_sweep() {
    let mut four = four(false);
    let rig = &mut four.rig;
    rig.commands
        .pay_owner(jar(), jane(), Uuid::nil(), Some("Tip Jar"), Some(&mut rig.grid), rig.now);
    assert!(rig.commands.take_told().is_empty());
    assert_eq!(rig.commands.take_name_lookups(), [jane()]);
    rig.named(&[(jane(), names("Jane Doe", "")), (john(), names("John Roe", ""))], &[]);
    let words = format!("Tip Jar <{}> of Jane Doe <{}>", jar(), jane());
    let told = rig.commands.take_told();
    assert_eq!(told.len(), 3, "{told:?}");
    assert!(told[0].starts_with(&format!("ctl: pay L$10 to {words}: sent")), "{told:?}");
    assert_eq!(told[1], format!("ctl: prices of {words}"));
    assert_eq!(told[2], "ctl: payees: listed 1");
    let answers = four.answers();
    assert_eq!(answers.len(), 2, "{answers:?}");
    assert!(matches!(&answers[0], Response::Ok(Some(text)) if text.starts_with("object: Tip Jar")));
    assert_eq!(answers[1], Response::Ok(Some(format!("{}\tJohn Roe\tunlimited", john()))));
}

#[test]
fn a_pass_in_which_the_time_of_all_is_up_answers_in_the_order_of_the_sweep() {
    let mut four = four(false);
    let rig = &mut four.rig;
    rig.wait(OFFER_LIMIT);
    let reason = format!(
        "the simulator did not say within {} s what the object {} offers and whose it is",
        OFFER_LIMIT.as_secs(),
        jar()
    );
    let words = format!("the object {}", jar());
    assert_eq!(
        rig.commands.take_told(),
        [
            refused_line(&format!("pay L$10 to {words}"), &reason),
            refused_line(&format!("prices of {words}"), &reason),
            "ctl: payees: listed 0".to_string(),
        ]
    );
    // The handler's payment had its turn in that pass.
    assert_eq!(rig.commands.take_name_lookups(), [id(0x73)]);
    assert_eq!(
        four.answers(),
        [Response::Error(reason.clone()), Response::Error(reason), Response::Ok(None)]
    );
}

#[test]
fn a_lost_session_answers_in_the_order_of_the_sweep() {
    let mut four = four(false);
    let rig = &mut four.rig;
    rig.commands.session_lost();
    let words = format!("the object {}", jar());
    assert_eq!(
        rig.commands.take_told(),
        [
            refused_line(&format!("pay L$10 to {words}"), NOT_CONNECTED),
            refused_line(&format!("prices of {words}"), NOT_CONNECTED),
            format!("ctl: payees refused: {NOT_CONNECTED}"),
        ]
    );
    let lost = Response::Error(NOT_CONNECTED.to_string());
    assert_eq!(four.answers(), [lost.clone(), lost.clone(), lost.clone(), lost]);
    four.rig.pass();
    assert_eq!(four.rig.calls(), []);
    four.rig.settled();
}

// ------------------------------------- what a second payment is told

fn under_way(amount: u32, words: &str) -> String {
    format!("a payment is under way: L${amount} to {words}; wait for its answer")
}

#[test]
fn a_second_payment_is_told_of_the_first_as_far_as_it_is_known() {
    let second = |rig: &mut Rig| error(&rig.pay_avatar(1, "John Roe"));
    // The name as given.
    let mut rig = Rig::new(config());
    rig.pay_avatar(10, "jane.doe");
    assert_eq!(second(&mut rig), under_way(10, "\"jane.doe\""));
    // The avatar with its UUID.
    let mut rig = Rig::new(config());
    rig.pay_avatar(10, &jane().to_string());
    assert_eq!(second(&mut rig), under_way(10, &jane().to_string()));
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    assert_eq!(second(&mut rig), under_way(10, &format!("Jane Doe <{}>", jane())));
    // The object, looked for and asked about.
    let late = id(0xED);
    let mut rig = Rig::new(config());
    rig.pay(10, PayTo::Object(late));
    assert_eq!(second(&mut rig), under_way(10, &format!("the object {late}")));
    let mut rig = Rig::new(config());
    rig.pay(10, PayTo::Object(jar()));
    assert_eq!(second(&mut rig), under_way(10, &format!("the object {}", jar())));
    rig.commands.pay_price(jar(), -2, &[-2; 4], Some(&mut rig.grid), rig.now);
    assert_eq!(second(&mut rig), under_way(10, &format!("the object {}", jar())));
    // With its name and its owner, once the simulator said them.
    rig.commands
        .pay_owner(jar(), jane(), Uuid::nil(), Some("Tip Jar"), Some(&mut rig.grid), rig.now);
    let owner = format!("Tip Jar <{}> of {}", jar(), jane());
    assert_eq!(second(&mut rig), under_way(10, &owner));
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    let named = format!("Tip Jar <{}> of Jane Doe <{}>", jar(), jane());
    assert_eq!(second(&mut rig), under_way(10, &named));
    assert_eq!(rig.calls().len(), 3);
}

#[test]
fn between_a_report_and_the_next_pass_the_handlers_payment_is_named() {
    let mut rig = Rig::new(config());
    let first = rig.paid_jane(10);
    let tips = rig.handler_pays(5, &john().to_string());
    rig.confirm(jane(), 10, 990);
    ok(&first);
    assert_eq!(error(&rig.pay_avatar(1, "Ann Other")), under_way(5, &format!("\"{}\"", john())));
    rig.pass();
    // Its turn has come: it is the one under way now.
    assert_eq!(error(&rig.pay_avatar(1, "Ann Other")), under_way(5, &john().to_string()));
    waiting(&tips);
}

#[test]
fn handlers_payments_whose_turn_comes_without_a_region_are_refused_one_after_the_other() {
    let mut rig = Rig::new(config());
    let first = rig.paid_jane(10);
    let one = rig.handler_pays(5, &john().to_string());
    let two = rig.handler_pays(6, &id(0x73).to_string());
    rig.confirm(jane(), 10, 990);
    ok(&first);
    rig.commands.take_name_lookups();
    rig.grid.offline = true;
    rig.pass();
    assert_eq!(error(&one), NOT_CONNECTED);
    assert_eq!(error(&two), NOT_CONNECTED);
    assert!(rig.commands.take_told().iter().all(|line| !line.contains("refused")));
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.commands.take_name_lookups(), Vec::<Uuid>::new());
    rig.settled();
}

// ------------------------------------------ the lines of the operator log

#[test]
fn a_refusal_in_the_call_that_gave_it_and_one_after_a_wait_are_written_apart() {
    let mut rig = Rig::new(config());
    let own = rig.grid.own;
    let reason = "the avatar cannot pay itself";
    // By its UUID: refused at once.
    assert_eq!(error(&rig.pay_avatar(10, &own.to_string())), reason);
    assert_eq!(rig.commands.take_told(), [format!("ctl: pay refused: {reason}")]);
    // By its name, searched for first.
    let answer = rig.pay_avatar(10, "Sit Bot");
    let query = find(&mut rig);
    rig.found(query, &[(own, "Sit Bot".into())]);
    assert_eq!(error(&answer), reason);
    assert_eq!(
        rig.commands.take_told(),
        [format!("ctl: pay L$10 to Sit Bot <{own}> refused: {reason}")]
    );
    // A `prices` of what takes no money: known at once, and after a look.
    let bench = id(0xBE);
    rig.grid.money.push((bench, bench, false));
    let reason = format!("the object {bench} does not take money");
    assert_eq!(error(&rig.prices_of(bench)), reason);
    assert_eq!(rig.commands.take_told(), [format!("ctl: prices refused: {reason}")]);
    let late = id(0xED);
    let answer = rig.prices_of(late);
    rig.grid.money.push((late, late, false));
    rig.commands.described(late, Some(&mut rig.grid), rig.now);
    let reason = format!("the object {late} does not take money");
    assert_eq!(error(&answer), reason);
    assert_eq!(
        rig.commands.take_told(),
        [format!("ctl: prices of the object {late} refused: {reason}")]
    );
}

#[test]
fn a_handlers_payment_and_the_pages_payees_write_no_refusal() {
    let mut rig = Rig::new(config());
    let own = rig.grid.own;
    error(&rig.handler_pays(10, &own.to_string()));
    let answer = rig.handler_pays(10, "Sit Bot");
    let query = find(&mut rig);
    rig.found(query, &[(own, "Sit Bot".into())]);
    error(&answer);
    let mut rig = Rig::new(PaymentsConfig {
        whitelist: Some(vec![Entry::Id(john())]),
        ..config()
    });
    let (reply, answer) = mpsc::channel();
    rig.commands
        .money_command(Origin::Page, Interface::Web, Request::Payees, reply, Some(&mut rig.grid), rig.now);
    rig.commands.session_lost();
    assert_eq!(error(&answer), NOT_CONNECTED);
    assert_eq!(rig.commands.take_told(), Vec::<String>::new());
}

// ------------------------------------------ whose command it is, across waits

#[test]
fn a_payment_stays_whose_it_is_across_its_waits() {
    use crate::events::SentBy;
    let mut rig = Rig::new(config());
    let operator = |rig: &mut Rig| {
        // A command of the operator at each wait: a `prices` refused at once.
        error(&rig.run(Interface::Ctl, Request::Prices("nothing".into())));
    };
    // A handler's, by UUID.
    let answer = rig.handler_pays(10, &jane().to_string());
    operator(&mut rig);
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    operator(&mut rig);
    rig.confirm(jane(), 10, 990);
    ok(&answer);
    rig.calls();
    // One that came through `xmpp`, by name.
    let (reply, answer) = mpsc::channel();
    let request = Request::Pay {
        amount: 20,
        payee: PayTo::Avatar("John Roe".into()),
        description: None,
    };
    rig.commands
        .money_command(Origin::Operator, Interface::Xmpp, request, reply, Some(&mut rig.grid), rig.now);
    operator(&mut rig);
    let query = find(&mut rig);
    rig.found(query, &[(john(), "John Roe".into())]);
    operator(&mut rig);
    rig.confirm(john(), 20, 970);
    ok(&answer);
    let told: Vec<String> = rig
        .commands
        .take_told()
        .into_iter()
        .filter(|line| !line.contains("prices"))
        .collect();
    let (jane, john) = (format!("Jane Doe <{}>", jane()), format!("John Roe <{}>", john()));
    assert_eq!(told.len(), 4, "{told:?}");
    assert!(told[0].starts_with(&format!("handler: pay L$10 to {jane}: sent")), "{told:?}");
    assert_eq!(told[1], format!("handler: pay L$10 to {jane}: made, balance L$990"));
    assert!(told[2].starts_with(&format!("xmpp: pay L$20 to {john}: sent")), "{told:?}");
    assert_eq!(told[3], format!("xmpp: pay L$20 to {john}: made, balance L$970"));
    let by: Vec<Option<SentBy>> = rig.commands.take_transactions().into_iter().map(|(_, by)| by).collect();
    assert_eq!(by, [Some(SentBy::Handler), Some(SentBy::Operator)]);
}

#[test]
fn a_description_is_held_back_by_the_restrictions_in_force_when_it_is_sent() {
    // Held when it is sent, not when it was given.
    let mut rig = Rig::new(config());
    let request = Request::Pay {
        amount: 5,
        payee: PayTo::Avatar(jane().to_string()),
        description: Some("for the hat".into()),
    };
    let answer = rig.run(Interface::Ctl, request.clone());
    hold(&mut rig, "sendim", None);
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    assert_eq!(rig.calls(), [Call::Pay(jane(), 5, TRANSACTION_GIFT, String::new())]);
    rig.confirm(jane(), 5, 995);
    assert!(ok(&answer).starts_with(DESCRIPTION_BLOCKED));
    // Lifted by then: sent.
    let mut rig = Rig::new(config());
    hold(&mut rig, "sendim", None);
    let answer = rig.run(Interface::Ctl, request);
    rig.grid.kept.reset();
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    assert_eq!(rig.calls(), [Call::Pay(jane(), 5, TRANSACTION_GIFT, "for the hat".into())]);
    rig.confirm(jane(), 5, 995);
    assert!(ok(&answer).starts_with("paid"));
}

// ------------------------------- every command at every wait, at the end

/// The stages a payment waits at, one rig each.
#[derive(Debug, Clone, Copy)]
enum Stage {
    Search,
    Naming,
    Description,
    Offer,
    OwnerName,
    Sent,
}

/// What the rig of a stage has under way: the operator's payment at the
/// stage, a handler's payment that waits its turn, a `prices` at the same
/// stage where it has one, a `payees` that waits for a name, a `touch`
/// that looks and one the simulator connection holds.
struct UnderWay {
    rig: Rig,
    pay: Receiver<Response>,
    held: Receiver<Response>,
    prices: Option<Receiver<Response>>,
    payees: Receiver<Response>,
    looking: Receiver<Response>,
    touching: Receiver<Response>,
}

fn under_way_at(stage: Stage) -> UnderWay {
    use russel_protocol::session::{Placement, Thing};
    let late = id(0xED);
    let mut rig = Rig::new(PaymentsConfig {
        unlimited: vec![Entry::Id(id(0x74))],
        ..config()
    });
    let pay = match stage {
        Stage::Search => rig.pay_avatar(10, "Jane Doe"),
        Stage::Naming => rig.pay_avatar(10, &jane().to_string()),
        Stage::Description => rig.pay(10, PayTo::Object(late)),
        Stage::Offer => rig.pay(10, PayTo::Object(jar())),
        Stage::OwnerName => {
            let answer = rig.pay(10, PayTo::Object(jar()));
            rig.describe(jar(), -2, &[-2; 4], jane(), "Tip Jar");
            answer
        }
        Stage::Sent => rig.paid_jane(10),
    };
    let prices = match stage {
        Stage::Description => Some(rig.prices_of(late)),
        Stage::Offer => Some(rig.prices_of(vendor())),
        Stage::OwnerName => {
            let answer = rig.prices_of(vendor());
            rig.describe(vendor(), -1, &[100, -1, -1, -1], john(), "Hat Vendor");
            Some(answer)
        }
        _ => None,
    };
    let held = rig.handler_pays(5, &john().to_string());
    let payees = rig.payees();
    // A collar holds `touchattach`: an object the simulator has not
    // described is looked for first; the door is in the world.
    hold(&mut rig, "touchattach", None);
    let door = id(0xD0);
    let thing = Thing {
        placement: Placement::InWorld,
        prims: vec![door],
        distance: Some(1.0),
    };
    rig.grid.things.push((door, thing));
    rig.grid.touch = Ok(Touch::Waiting);
    let touch = |rig: &mut Rig, object: Uuid| {
        let (reply, answer) = mpsc::channel();
        let request = Request::Touch(object.to_string(), Aim::default());
        rig.commands.handle(request, reply, Some(&mut rig.grid), rig.now);
        answer
    };
    let looking = touch(&mut rig, id(0xD1));
    let touching = touch(&mut rig, door);
    for answer in [&pay, &held, &payees, &looking, &touching].into_iter().chain(prices.as_ref()) {
        waiting(answer);
    }
    rig.calls();
    rig.commands.take_told();
    UnderWay {
        rig,
        pay,
        held,
        prices,
        payees,
        looking,
        touching,
    }
}

/// Answered exactly once, and nothing more to come.
fn answered_once(answer: &Receiver<Response>, what: &str) -> Response {
    let first = answer.try_recv().unwrap_or_else(|e| panic!("{what}: no answer: {e:?}"));
    assert_eq!(answer.try_recv(), Err(mpsc::TryRecvError::Disconnected), "{what}");
    first
}

const STAGES: [Stage; 6] = [
    Stage::Search,
    Stage::Naming,
    Stage::Description,
    Stage::Offer,
    Stage::OwnerName,
    Stage::Sent,
];

#[test]
fn a_lost_session_answers_every_command_at_every_wait_once() {
    for stage in STAGES {
        let what = format!("{stage:?}");
        let mut under = under_way_at(stage);
        under.rig.commands.session_lost();
        let lost = Response::Error(NOT_CONNECTED.to_string());
        match stage {
            Stage::Sent => assert!(
                matches!(answered_once(&under.pay, &what), Response::Error(reason) if reason.contains("session was lost")),
                "{what}"
            ),
            _ => assert_eq!(answered_once(&under.pay, &what), lost, "{what}"),
        }
        assert_eq!(answered_once(&under.held, &what), lost, "{what}");
        if let Some(prices) = &under.prices {
            assert_eq!(answered_once(prices, &what), lost, "{what}");
        }
        assert_eq!(answered_once(&under.payees, &what), lost, "{what}");
        let gone = Response::Error("the session was lost".to_string());
        assert_eq!(answered_once(&under.looking, &what), gone, "{what}");
        assert_eq!(answered_once(&under.touching, &what), gone, "{what}");
        assert!(under.rig.commands.tasks.is_empty(), "{what}");
        assert_eq!(under.rig.commands.next_deadline(), None, "{what}");
        under.rig.pass();
        assert_eq!(under.rig.calls(), [], "{what}");
    }
}

#[test]
fn a_stop_answers_the_payment_drops_the_handlers_and_the_logout_the_rest() {
    for stage in STAGES {
        let what = format!("{stage:?}");
        let mut under = under_way_at(stage);
        under.rig.commands.money_stop();
        // The handler's payment that waited is dropped unanswered.
        assert_eq!(under.held.try_recv(), Err(mpsc::TryRecvError::Disconnected), "{what}");
        match answered_once(&under.pay, &what) {
            Response::Error(reason) if matches!(stage, Stage::Sent) => {
                assert!(reason.contains("bot stopped before"), "{what}: {reason}")
            }
            other => assert_eq!(other, Response::Error("the bot is stopping".to_string()), "{what}"),
        }
        // The rest waits for the end of the session the logout brings.
        for answer in [&under.payees, &under.looking, &under.touching]
            .into_iter()
            .chain(under.prices.as_ref())
        {
            waiting(answer);
        }
        under.rig.commands.session_lost();
        if let Some(prices) = &under.prices {
            answered_once(prices, &what);
        }
        for answer in [&under.payees, &under.looking, &under.touching] {
            answered_once(answer, &what);
        }
        assert!(under.rig.commands.tasks.is_empty(), "{what}");
        assert_eq!(under.rig.commands.next_deadline(), None, "{what}");
    }
}

#[test]
fn commands_answered_last_first_get_each_their_own_answer() {
    use russel_protocol::session::{Placement, Thing};
    let late = id(0xED);
    let mut rig = Rig::new(PaymentsConfig {
        unlimited: vec![Entry::Id(john())],
        ..config()
    });
    hold(&mut rig, "touchattach", None);
    // No inventory service: the UUID is no item the touch waits for.
    rig.grid.no_inventory = true;
    let pay = rig.pay(10, PayTo::Object(late));
    let prices = rig.prices_of(late);
    let payees = rig.payees();
    let (reply, touch) = mpsc::channel();
    rig.commands.handle(
        Request::Touch(late.to_string(), Aim::default()),
        reply,
        Some(&mut rig.grid),
        rig.now,
    );
    assert_eq!(rig.calls(), [Call::LookFor(late), Call::LookFor(late), Call::LookFor(late)]);
    assert_eq!(rig.commands.take_name_lookups(), [john()]);
    // The name service first, for what was given third.
    rig.named(&[(john(), names("John Roe", ""))], &[]);
    assert_eq!(
        answered_once(&payees, "payees"),
        Response::Ok(Some(format!("{}\tJohn Roe\tunlimited", john())))
    );
    // Then the simulator describes the object: the touch first.
    rig.grid.money.push((late, late, true));
    let thing = Thing {
        placement: Placement::InWorld,
        prims: vec![late],
        distance: Some(1.0),
    };
    rig.grid.things.push((late, thing));
    rig.commands.described(late, Some(&mut rig.grid), rig.now);
    assert_eq!(answered_once(&touch, "touch"), Response::Ok(None));
    assert_eq!(
        rig.calls(),
        [
            Call::Touch(late),
            Call::PayPrice(late),
            Call::OwnerOf(late),
            Call::PayPrice(late),
            Call::OwnerOf(late)
        ]
    );
    // Whose it is, then what it offers, then the owner's name.
    rig.commands
        .pay_owner(late, jane(), Uuid::nil(), Some("Box"), Some(&mut rig.grid), rig.now);
    rig.commands.pay_price(late, -2, &[-2; 4], Some(&mut rig.grid), rig.now);
    rig.named(&[(jane(), names("Jane Doe", ""))], &[]);
    let Response::Ok(Some(text)) = answered_once(&prices, "prices") else {
        panic!("prices answered")
    };
    assert!(text.starts_with("object: Box\nowner: Jane Doe"), "{text}");
    waiting(&pay);
    assert_eq!(rig.calls(), [Call::Pay(late, 10, TRANSACTION_PAY_OBJECT, "Box".into())]);
    let info = TransactionInfo {
        kind: TRANSACTION_PAY_OBJECT,
        ..gift(rig.grid.own, jane(), 10)
    };
    rig.report(990, true, "You paid Box.", Some(info));
    let Response::Ok(Some(text)) = answered_once(&pay, "pay") else {
        panic!("pay answered")
    };
    assert!(text.starts_with(&format!("paid L$10 to Box <{late}> of Jane Doe")), "{text}");
    assert!(rig.commands.tasks.is_empty());
    assert_eq!(rig.commands.next_deadline(), None);
}
