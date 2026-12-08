//! The auto-accept rules as handlers and lists: `perms autoaccept`,
//! `perms revoke` and the rule lines of `perms status` are a short form
//! over them, as `autoreply` is over the handler `autoreply`. A kind's
//! rule and exceptions are read off its handler and lists, changed as
//! `perms::Rules` changes them, and written back as a shape: the handler
//! a rule needs, made when there is none, the entries of its filter that
//! name the kind's own lists, and what those lists hold. An entry that
//! names no list of the kind, and every other part of a handler, is the
//! operator's and is left as it is.
//!
//! A kind has one handler. The four script permissions share
//! `accept-script`, which has an entry for each permission whose rule is
//! not `all`: the request does not ask for it, RLV grants it, or the
//! sender is in its lists.

use super::{Entry as Part, Expr, Handlers, Is, Left, ListSide, Listed, Right, Test, Word};
use russel_core::control::{FilterOp, PermsRequest};
use russel_core::events::{self, Type, Value};
use russel_core::perms::{self, Entry, Kind, Rule, Rules};

/// The handler of the script permissions.
const SCRIPT: &str = "accept-script";

/// The prefixes of the lists of entries and of exceptions.
const ACCEPT: &str = "accept";
const EXCEPT: &str = "except";

/// The script permissions, which share the event `request:script`.
const SCRIPT_PERMISSIONS: [Kind; 4] = [Kind::Anim, Kind::Attach, Kind::Controls, Kind::Camera];

/// What an entry of a rule's handler reads of a request: each has a list
/// of entries and a list of exceptions of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Reads {
    /// `$ev.sender.person`: the avatar that sent it, or owns what did.
    Person,
    /// `$ev.sender`: the object that sent it.
    Sender,
    /// `$ev.group`: the group of an invitation.
    Group,
    /// `$ev.experience`: the experience of an experience request.
    Experience,
}

impl Reads {
    fn word(self) -> &'static str {
        match self {
            Reads::Person => "$ev.sender.person",
            Reads::Sender => "$ev.sender",
            Reads::Group => "$ev.group",
            Reads::Experience => "$ev.experience",
        }
    }

    /// The type of the list: what an entry is kept as in it.
    fn ty(self) -> Type {
        match self {
            Reads::Person => Type::Avatar,
            Reads::Sender => Type::Object,
            Reads::Group => Type::Group,
            Reads::Experience => Type::Experience,
        }
    }

    fn list_suffix(self) -> &'static str {
        match self {
            Reads::Person => "",
            Reads::Sender => "-objects",
            Reads::Group => "-groups",
            Reads::Experience => "-ids",
        }
    }
}

/// What the entries of a kind read, each with lists of its own.
fn reads(kind: Kind) -> &'static [Reads] {
    match kind {
        Kind::Tp | Kind::TpRequest | Kind::Friend | Kind::Inventory => &[Reads::Person],
        Kind::Anim | Kind::Attach | Kind::Controls | Kind::Camera => &[Reads::Person, Reads::Sender],
        Kind::Group => &[Reads::Person, Reads::Group],
        Kind::Experience => &[Reads::Person, Reads::Sender, Reads::Experience],
    }
}

fn is_script(kind: Kind) -> bool {
    SCRIPT_PERMISSIONS.contains(&kind)
}

/// Whether an object can send a request of the kind: one a group owns
/// has no person, and an exception that is an avatar is none of its.
fn from_objects(kind: Kind) -> bool {
    is_script(kind) || matches!(kind, Kind::Inventory | Kind::Experience)
}

/// Whether RLV can grant the permission (see `rlv-restrictions`,
/// "Acceptances that RLV switches on").
fn rlv_grants(kind: Kind) -> bool {
    matches!(kind, Kind::Attach | Kind::Controls)
}

/// `accept-anim-objects`, `except-tp`.
fn list_name(prefix: &str, kind: Kind, reads: Reads) -> String {
    format!("{prefix}-{kind}{}", reads.list_suffix())
}

/// The handler of a kind: `accept-tp`, `accept-script`.
fn handler_name(kind: Kind) -> String {
    match is_script(kind) {
        true => SCRIPT.to_string(),
        false => format!("accept-{kind}"),
    }
}

/// The event of a kind's handler.
fn event_of(kind: Kind) -> String {
    match is_script(kind) {
        true => "request:script".to_string(),
        false => format!("request:{kind}"),
    }
}

/// A test as a handler keeps it.
fn test(left: &str, op: FilterOp, right: Right) -> Test {
    Test {
        left: Left::Value(Word::read(left).expect("a value of a request")),
        op,
        right,
    }
}

fn member(left: &str, op: FilterOp, list: &str) -> Test {
    let list = ListSide {
        list: Listed::Named(list.to_string()),
        method: None,
    };
    test(left, op, Right::List(list))
}

fn written(left: &str, op: FilterOp, word: &str) -> Test {
    test(left, op, Right::Word(Word::Literal(word.to_string())))
}

/// An entry of tests of which one has to hold: a test alone, or an
/// expression.
fn any_of(mut tests: Vec<Test>) -> Part {
    match tests.len() {
        1 => Part::Test(tests.remove(0)),
        _ => Part::Expression(Expr::Or(tests.into_iter().map(Expr::Test).collect())),
    }
}

/// The tests an entry of a script permission begins with: the request
/// does not ask for it, or RLV grants it.
fn script_front(kind: Kind) -> Vec<Test> {
    let mut front = Vec::new();
    if is_script(kind) {
        front.push(written("$ev.permissions", FilterOp::NotContains, kind.name()));
        if rlv_grants(kind) {
            front.push(written("$ev.granted", FilterOp::Contains, kind.name()));
        }
    }
    front
}

/// The entries a kind's handler is made with and that the short form
/// never removes: an invitation that costs nothing.
fn fixed(kind: Kind) -> Vec<Part> {
    match kind {
        Kind::Group => vec![Part::Test(written("$ev.fee", FilterOp::Eq, "0"))],
        _ => Vec::new(),
    }
}

/// The entry on the kind's lists of entries: one of them holds the
/// request's sender, object, group or experience.
fn entry_on_lists(kind: Kind) -> Part {
    let mut tests = script_front(kind);
    for reads in reads(kind) {
        tests.push(member(reads.word(), FilterOp::In, &list_name(ACCEPT, kind, *reads)));
    }
    any_of(tests)
}

/// The entry on one list of exceptions: the request's value is not in it.
/// For a kind an object can ask for, a request with no avatar behind it,
/// from a group's object or one whose owner the grid has not confirmed,
/// passes a list of avatars.
fn entry_on_exceptions(kind: Kind, reads: Reads) -> Part {
    let mut tests = script_front(kind);
    if reads == Reads::Person && from_objects(kind) {
        tests.push(test(reads.word(), FilterOp::Is, Right::Is(Is::Null)));
    }
    tests.push(member(reads.word(), FilterOp::NotIn, &list_name(EXCEPT, kind, reads)));
    any_of(tests)
}

/// Whether one of the tests of an entry names one of `lists`.
fn names_any(part: &Part, lists: &[String]) -> bool {
    let named = |test: &&Test| test.named_list().is_some_and(|name| lists.iter().any(|list| list == name));
    part.tests().iter().any(named)
}

/// The kind's lists of entries.
fn entry_lists(kind: Kind) -> Vec<String> {
    reads(kind).iter().map(|reads| list_name(ACCEPT, kind, *reads)).collect()
}

/// The lists of the kind's own entries: its lists of entries and of
/// exceptions.
fn own_lists(kind: Kind) -> Vec<String> {
    let lists = reads(kind)
        .iter()
        .flat_map(|reads| [list_name(ACCEPT, kind, *reads), list_name(EXCEPT, kind, *reads)]);
    lists.collect()
}

/// The entries of a rule: none for `all`.
fn entries_of(rule: &Rule) -> &[Entry] {
    match rule {
        Rule::All => &[],
        Rule::List(entries) => entries,
    }
}

/// A rule and its exceptions.
type Shape = (Rule, Vec<Entry>);

/// The rule and exceptions of a kind nobody gave one.
fn nothing() -> Shape {
    (Rule::List(Vec::new()), Vec::new())
}

/// What a handler of a rule was before the short form changed it, for
/// when the change fails.
struct Kept {
    name: String,
    filter: Vec<Part>,
    checks: Vec<super::Reading>,
    enabled: bool,
    limited: bool,
    rate: Option<(std::time::Instant, u64)>,
}

impl Handlers {
    /// Answers a `perms` command, but `perms waiting`, which is the bot's.
    pub(super) fn perms(&mut self, request: &PermsRequest) -> Option<Result<String, String>> {
        match request {
            PermsRequest::Autoaccept { kind, who } => Some(self.perms_change(kind, who, true)),
            PermsRequest::Revoke { kind, who } => Some(self.perms_change(kind, who, false)),
            PermsRequest::Status => Some(Ok(self.perms_status())),
            PermsRequest::Waiting => None,
        }
    }

    /// Sets up the rules of the config, as `perms` commands would have
    /// them; the log names what was made.
    pub(super) fn set_up_rules(&mut self, rules: &Rules) {
        for kind in Kind::ALL {
            let new = (rules.rule(kind).clone(), rules.exceptions(kind).to_vec());
            if new == nothing() {
                continue;
            }
            let old = self.read_rule(kind);
            match self.write_rule(kind, &old, &new) {
                Ok(made) if made.is_empty() => {}
                Ok(made) => self.log.push(format!("the config's rule for {kind} made {}", made.join(", "))),
                Err(reason) => russel_core::info!("the config's rule for {kind} was not set up: {reason}"),
            }
        }
    }

    /// `perms autoaccept` and `perms revoke`: one line for each `who`,
    /// saying what changed.
    fn perms_change(&mut self, kind: &str, who: &[String], add: bool) -> Result<String, String> {
        let kind = Kind::parse(kind).ok_or_else(|| format!("`{kind}` is no kind of request; the kinds are {}", perms::KINDS))?;
        let is_all = |who: &String| who.trim().eq_ignore_ascii_case("all");
        let old = self.read_rule(kind);
        let mut rules = Rules::default();
        rules.set_rule(kind, old.0.clone());
        rules.set_exceptions(kind, old.1.clone());
        let changes = match who {
            [] => return Err("say whom: `all`, or avatars' names and UUIDs".to_string()),
            [all] if is_all(all) => vec![match add {
                true => rules.autoaccept_all(kind),
                false => rules.revoke_all(kind),
            }],
            who if who.iter().any(is_all) => {
                return Err("`all` stands alone: it cannot be given together with a name or a UUID".to_string())
            }
            who => {
                // All of them are read before any of them changes a rule.
                let entries = who.iter().map(|who| Entry::parse(who)).collect::<Result<Vec<_>, _>>()?;
                let mut change = |entry| match add {
                    true => rules.autoaccept(kind, entry),
                    false => rules.revoke(kind, entry),
                };
                entries.into_iter().map(&mut change).collect()
            }
        };
        let new = (rules.rule(kind).clone(), rules.exceptions(kind).to_vec());
        self.write_rule(kind, &old, &new)?;
        let lines: Vec<String> = changes.into_iter().map(|change| change.line).collect();
        Ok(lines.join("\n"))
    }

    /// The rule lines of `perms status`, read off the handlers and lists,
    /// each with the handler it needs when that does not act.
    fn perms_status(&self) -> String {
        let mut rules = Rules::default();
        for kind in Kind::ALL {
            let (rule, exceptions) = self.read_rule(kind);
            rules.set_rule(kind, rule);
            rules.set_exceptions(kind, exceptions);
        }
        let status = rules.status();
        let line = |(kind, line): (Kind, &str)| match self.off(kind, rules.rule(kind)) {
            Some(off) => format!("{line} (off: {off})"),
            None => line.to_string(),
        };
        Kind::ALL.into_iter().zip(status.lines()).map(line).collect::<Vec<_>>().join("\n")
    }

    /// The handler the rule of `kind` needs, when it is disabled or gone.
    fn off(&self, kind: Kind, rule: &Rule) -> Option<String> {
        if *rule == Rule::List(Vec::new()) {
            return None;
        }
        let name = handler_name(kind);
        let acts = self
            .list
            .iter()
            .position(|handler| handler.name == name)
            .is_some_and(|index| self.active(index));
        (!acts).then_some(name)
    }

    /// Whether the list `name` exists and holds something.
    fn holds(&self, name: &str) -> bool {
        self.lists.get(name).is_some_and(|list| !list.values().is_empty())
    }

    /// The entries the lists of a kind with this prefix hold, in the
    /// order of the first list that holds each.
    fn entries_in(&self, prefix: &str, kind: Kind) -> Vec<Entry> {
        let mut entries = Vec::new();
        for reads in reads(kind) {
            let Some(list) = self.lists.get(&list_name(prefix, kind, *reads)) else {
                continue;
            };
            for value in list.values() {
                let entry = match value {
                    Value::Name(key) => Entry::Name {
                        key: key.clone(),
                        shown: list.written(key).to_string(),
                    },
                    value => match value.at(&["uuid".to_string()]) {
                        Value::Uuid(uuid) => Entry::Id(uuid),
                        _ => continue,
                    },
                };
                if !entries.contains(&entry) {
                    entries.push(entry);
                }
            }
        }
        entries
    }

    /// The handler of a kind, when it exists for the kind's event: one of
    /// that name for another event accepts no request of the kind.
    fn handler_of(&self, kind: Kind) -> Option<usize> {
        let (name, event) = (handler_name(kind), event_of(kind));
        self.list
            .iter()
            .position(|handler| handler.name == name && handler.event.name == event)
    }

    /// The rule and the exceptions of a kind as its handler and lists
    /// hold them: `all` where the handler has no entry on the kind's
    /// lists of entries.
    fn read_rule(&self, kind: Kind) -> Shape {
        let lists = entry_lists(kind);
        let all = self
            .handler_of(kind)
            .is_some_and(|index| !self.list[index].filter.iter().any(|part| names_any(part, &lists)));
        let rule = match all {
            true => Rule::All,
            false => Rule::List(self.entries_in(ACCEPT, kind)),
        };
        (rule, self.entries_in(EXCEPT, kind))
    }

    /// Brings the handler and lists of a kind from the rule `old` to the
    /// rule `new`, and enables the kind's handler. Returns what was made.
    /// When one of them refuses, nothing changes.
    fn write_rule(&mut self, kind: Kind, old: &Shape, new: &Shape) -> Result<Vec<String>, String> {
        let lists = self.lists.clone();
        let kept: Vec<Kept> = self
            .list
            .iter()
            .map(|handler| Kept {
                name: handler.name.clone(),
                filter: handler.filter.clone(),
                checks: handler.checks.clone(),
                enabled: handler.enabled,
                limited: handler.limited,
                rate: handler.rate,
            })
            .collect();
        let mut made = Vec::new();
        let outcome = self.shape(kind, old, new, &mut made);
        if outcome.is_err() {
            self.lists = lists;
            self.list.retain(|handler| kept.iter().any(|kept| kept.name == handler.name));
            for (handler, kept) in self.list.iter_mut().zip(kept) {
                handler.filter = kept.filter;
                handler.checks = kept.checks;
                handler.enabled = kept.enabled;
                handler.limited = kept.limited;
                handler.rate = kept.rate;
            }
        }
        outcome.map(|()| made)
    }

    fn shape(&mut self, kind: Kind, old: &Shape, new: &Shape, made: &mut Vec<String>) -> Result<(), String> {
        let name = handler_name(kind);
        // The handler, while the rule or the exceptions say something;
        // and kept up while it exists.
        if *new == nothing() && !self.exists(&name) {
            // Nothing to keep up but the lists, which let go of what went.
            self.change_entries(ACCEPT, kind, entries_of(&old.0), &[]);
            self.change_entries(EXCEPT, kind, &old.1, &[]);
            return Ok(());
        }
        // The lists of entries: the handler's filter names them all, for
        // `accept-script` those of the four permissions.
        let with = match is_script(kind) {
            true => SCRIPT_PERMISSIONS.to_vec(),
            false => vec![kind],
        };
        for of in &with {
            for reads in reads(*of) {
                self.ensure_list(&list_name(ACCEPT, *of, *reads), reads.ty(), made)?;
            }
        }
        match entries_of(&new.0) {
            [] => {
                for reads in reads(kind) {
                    self.lists.empty(&list_name(ACCEPT, kind, *reads));
                }
            }
            entries => self.change_entries(ACCEPT, kind, entries_of(&old.0), entries),
        }
        // The exceptions: their lists, once there is one.
        if !new.1.is_empty() {
            for reads in reads(kind) {
                self.ensure_list(&list_name(EXCEPT, kind, *reads), reads.ty(), made)?;
            }
        }
        self.change_entries(EXCEPT, kind, &old.1, &new.1);
        // The handler, and the entries of its filter on the kind's lists.
        // A new `accept-script` has the entries of every script
        // permission, which has had no rule but an empty list until now.
        let fresh = self.make(&name, &event_of(kind), fixed(kind), made)?;
        let index = self.find(&name)?;
        for of in with {
            if of == kind || fresh {
                let all = of == kind && new.0 == Rule::All;
                self.sync_entries(index, of, all);
            }
        }
        // Read again from now on; and the handler acts.
        match self.list[index].enabled {
            true => self.list[index].checks = self.check(index)?,
            false => drop(self.enable(index)?),
        }
        Ok(())
    }

    /// Gives the handler at `index` the entries of `kind` that its rule,
    /// `all` or a list, and its lists of exceptions as they hold now ask
    /// for: they keep their places, the others of the kind go, and those
    /// it had not are added at the end. The entries of other kinds and
    /// the operator's stay.
    fn sync_entries(&mut self, index: usize, kind: Kind, all: bool) {
        let mut desired = Vec::new();
        if !all {
            desired.push(entry_on_lists(kind));
        }
        for reads in reads(kind) {
            if self.holds(&list_name(EXCEPT, kind, *reads)) {
                desired.push(entry_on_exceptions(kind, *reads));
            }
        }
        let own = own_lists(kind);
        let handler = &mut self.list[index];
        let mut kept: Vec<Part> = Vec::new();
        for part in &handler.filter {
            let wanted = desired.contains(part) && !kept.contains(part);
            if !names_any(part, &own) || wanted {
                kept.push(part.clone());
            }
        }
        for part in desired {
            if !kept.contains(&part) {
                kept.push(part);
            }
        }
        handler.filter = kept;
    }

    /// The list `name` of the type `ty`, made when there is none.
    fn ensure_list(&mut self, name: &str, ty: Type, made: &mut Vec<String>) -> Result<(), String> {
        let new = self.lists.get(name).is_none();
        self.lists.ensure(name, ty)?;
        if new {
            made.push(format!("the list {name}"));
        }
        Ok(())
    }

    /// Takes out of the lists with this prefix the entries of `old` that
    /// `new` has not, and adds those of `new` that `old` had not: a name
    /// to the list of avatars, a UUID to every list.
    fn change_entries(&mut self, prefix: &str, kind: Kind, old: &[Entry], new: &[Entry]) {
        for reads in reads(kind) {
            let list = list_name(prefix, kind, *reads);
            let value = |entry: &Entry| match entry {
                Entry::Name { .. } if *reads != Reads::Person => None,
                entry => events::read(reads.ty(), &entry.to_string()).ok(),
            };
            for entry in old.iter().filter(|entry| !new.contains(entry)) {
                if let Some(value) = value(entry) {
                    self.lists.remove_value(&list, &value);
                }
            }
            for entry in new.iter().filter(|entry| !old.contains(entry)) {
                if let Some(value) = value(entry) {
                    self.lists.insert(&list, value, &entry.to_string());
                }
            }
        }
    }

    /// Makes the handler `name` for `event` with `filter` and the action
    /// `accept $ev`, disabled, when there is none. Whether it was made.
    fn make(&mut self, name: &str, event: &str, filter: Vec<Part>, made: &mut Vec<String>) -> Result<bool, String> {
        if self.exists(name) {
            return Ok(false);
        }
        self.can_make(name)?;
        let mut handler = super::Handler::new(name, Handlers::event_named(event)?);
        handler.filter = filter;
        handler.action = Handlers::read_action(name, &["accept".to_string(), "$ev".to_string()])?;
        self.list.push(handler);
        made.push(format!("the handler {name}"));
        Ok(true)
    }
}
