//! The auto-accept rules as handlers and lists: `perms autoaccept`,
//! `perms revoke` and the rule lines of `perms status` are a short form
//! over them, as `autoreply` is over the handler `autoreply`. A kind's
//! rule and exceptions are read off its handlers and lists, changed as
//! `perms::Rules` changes them, and written back as a shape: the handlers
//! a rule needs, made when there are none, the tests that name the kind's
//! own lists, and what those lists hold. A test that names another list,
//! and every other part of a handler, is the operator's and is left as
//! it is.

use super::{Handlers, Listed, Right, Test, Word};
use russel_core::control::{FilterOp, PermsRequest};
use russel_core::events::{self, Type, Value};
use russel_core::perms::{self, Entry, Kind, Rule, Rules};

/// The handler that accepts a script request whose every permission is
/// auto-accepted from everyone, and the list of those permissions.
const SCRIPT: &str = "accept-script";
const SCRIPT_KINDS: &str = "accept-script-kinds";

/// The prefixes of the lists of entries and of exceptions.
const ACCEPT: &str = "accept";
const EXCEPT: &str = "except";

/// The script permissions, which share the event `request:script`.
const SCRIPT_PERMISSIONS: [Kind; 4] = [Kind::Anim, Kind::Attach, Kind::Controls, Kind::Camera];

/// What a test of a rule's handler reads of a request: each has a handler
/// and a list of entries of its own, and a list of exceptions.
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

    fn handler_suffix(self) -> &'static str {
        match self {
            Reads::Person => "",
            Reads::Sender => ":object",
            Reads::Group => ":group",
            Reads::Experience => ":experience",
        }
    }
}

/// What the handlers of a kind read, the first being its own handler,
/// on which the others depend.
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

/// `accept-anim-objects`, `except-tp`.
fn list_name(prefix: &str, kind: Kind, reads: Reads) -> String {
    format!("{prefix}-{kind}{}", reads.list_suffix())
}

/// `accept-anim:object`, `accept-tp`.
fn handler_name(kind: Kind, reads: Reads) -> String {
    format!("accept-{kind}{}", reads.handler_suffix())
}

/// The event of a kind's handlers.
fn event_of(kind: Kind) -> String {
    match is_script(kind) {
        true => "request:script".to_string(),
        false => format!("request:{kind}"),
    }
}

/// A test as a handler keeps it.
fn test(left: &str, op: FilterOp, right: Right) -> Test {
    Test {
        left: Word::read(left).expect("a value of a request"),
        op,
        right,
    }
}

fn member(left: &str, op: FilterOp, list: &str) -> Test {
    test(left, op, Right::List(Listed::Named(list.to_string())))
}

/// The tests a kind's handlers are made with and that the short form
/// never removes: a script permission alone, an invitation that costs
/// nothing.
fn fixed(kind: Kind) -> Vec<Test> {
    let written = |text: &str| Right::Word(Word::Literal(text.to_string()));
    match kind {
        kind if is_script(kind) => vec![test("$ev.kind", FilterOp::Eq, written(kind.name()))],
        Kind::Group => vec![test("$ev.fee", FilterOp::Eq, written("0"))],
        _ => Vec::new(),
    }
}

/// The value a kind is kept as in `accept-script-kinds`.
fn kind_value(kind: Kind) -> Value {
    events::read(Type::RequestKind, kind.name()).expect("a kind is a request's kind")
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

/// What a handler of a rule was before the short form changed it, for
/// when the change fails.
struct Kept {
    name: String,
    tests: Vec<Test>,
    checks: Vec<super::Check>,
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
            if new == (Rule::List(Vec::new()), Vec::new()) {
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
    /// each with the handlers it needs that do not act.
    fn perms_status(&self) -> String {
        let mut rules = Rules::default();
        for kind in Kind::ALL {
            let (rule, exceptions) = self.read_rule(kind);
            rules.set_rule(kind, rule);
            rules.set_exceptions(kind, exceptions);
        }
        let status = rules.status();
        let line = |(kind, line): (Kind, &str)| match self.off(kind, rules.rule(kind)) {
            off if off.is_empty() => line.to_string(),
            off => format!("{line} (off: {})", off.join(", ")),
        };
        Kind::ALL.into_iter().zip(status.lines()).map(line).collect::<Vec<_>>().join("\n")
    }

    /// The handlers the rule of `kind` needs that are disabled or gone.
    fn off(&self, kind: Kind, rule: &Rule) -> Vec<String> {
        let needed: Vec<String> = match rule {
            Rule::All if is_script(kind) => vec![SCRIPT.to_string()],
            Rule::All => vec![handler_name(kind, Reads::Person)],
            Rule::List(entries) if entries.is_empty() => Vec::new(),
            Rule::List(_) => reads(kind)
                .iter()
                .filter(|reads| self.holds(&list_name(ACCEPT, kind, **reads)))
                .map(|reads| handler_name(kind, *reads))
                .collect(),
        };
        let acts = |name: &String| {
            self.list
                .iter()
                .position(|handler| handler.name == *name)
                .is_some_and(|index| self.active(index))
        };
        needed.into_iter().filter(|name| !acts(name)).collect()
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

    /// Whether a script permission is auto-accepted from everyone.
    fn script_all(&self, kind: Kind) -> bool {
        let list = self.lists.get(SCRIPT_KINDS);
        list.is_some_and(|list| list.values().contains(&kind_value(kind)))
    }

    /// The rule and the exceptions of a kind as its handlers and lists
    /// hold them.
    fn read_rule(&self, kind: Kind) -> Shape {
        let all = match is_script(kind) {
            true => self.script_all(kind),
            false => {
                let own = handler_name(kind, Reads::Person);
                let entries = list_name(ACCEPT, kind, Reads::Person);
                let on_entries = |test: &Test| test.op == FilterOp::In && test.right == Right::List(Listed::Named(entries.clone()));
                // A handler of that name for another event accepts no
                // request of the kind.
                let handler = self
                    .list
                    .iter()
                    .find(|handler| handler.name == own && handler.event.name == event_of(kind));
                handler.is_some_and(|handler| !handler.tests.iter().any(on_entries))
            }
        };
        let rule = match all {
            true => Rule::All,
            false => Rule::List(self.entries_in(ACCEPT, kind)),
        };
        (rule, self.entries_in(EXCEPT, kind))
    }

    /// Brings the handlers and lists of a kind from the rule `old` to the
    /// rule `new`, and enables the kind's handlers. Returns what was
    /// made. When one of them refuses, nothing changes.
    fn write_rule(&mut self, kind: Kind, old: &Shape, new: &Shape) -> Result<Vec<String>, String> {
        let lists = self.lists.clone();
        let kept: Vec<Kept> = self
            .list
            .iter()
            .map(|handler| Kept {
                name: handler.name.clone(),
                tests: handler.tests.clone(),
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
                handler.tests = kept.tests;
                handler.checks = kept.checks;
                handler.enabled = kept.enabled;
                handler.limited = kept.limited;
                handler.rate = kept.rate;
            }
        }
        outcome.map(|()| made)
    }

    fn shape(&mut self, kind: Kind, old: &Shape, new: &Shape, made: &mut Vec<String>) -> Result<(), String> {
        let (old_entries, new_entries) = (entries_of(&old.0), entries_of(&new.0));
        // The kind's own handlers, with their lists of entries, while the
        // rule accepts somebody by them; and kept up while they exist.
        let own = !new_entries.is_empty() || (new.0 == Rule::All && !is_script(kind));
        let exists = reads(kind).iter().any(|reads| self.exists(&handler_name(kind, *reads)));
        if own || exists {
            for reads in reads(kind) {
                self.ensure_list(&list_name(ACCEPT, kind, *reads), reads.ty(), made)?;
            }
        }
        match new_entries.is_empty() {
            true => {
                for reads in reads(kind) {
                    self.lists.empty(&list_name(ACCEPT, kind, *reads));
                }
            }
            false => self.change_entries(ACCEPT, kind, old_entries, new_entries),
        }
        // The exceptions: their lists, once there is one.
        if !new.1.is_empty() {
            for reads in reads(kind) {
                self.ensure_list(&list_name(EXCEPT, kind, *reads), reads.ty(), made)?;
            }
        }
        self.change_entries(EXCEPT, kind, &old.1, &new.1);
        if own {
            for reads in reads(kind) {
                let mut tests = fixed(kind);
                tests.push(self.entry_test(kind, *reads));
                self.make(&handler_name(kind, *reads), &event_of(kind), tests, made)?;
            }
        }
        // A script permission from everyone.
        if is_script(kind) {
            match new.0 {
                Rule::All => {
                    self.ensure_list(SCRIPT_KINDS, Type::RequestKind, made)?;
                    self.lists.insert(SCRIPT_KINDS, kind_value(kind), kind.name());
                    let tests = vec![member("$ev.permissions", FilterOp::In, SCRIPT_KINDS)];
                    self.make(SCRIPT, "request:script", tests, made)?;
                }
                Rule::List(_) => self.lists.remove_value(SCRIPT_KINDS, &kind_value(kind)),
            }
        }
        // The tests on the kind's own lists, in every handler that has
        // them.
        let mut touched = Vec::new();
        for reads in reads(kind) {
            let name = handler_name(kind, *reads);
            let Ok(index) = self.find(&name) else {
                continue;
            };
            let mut desired = Vec::new();
            if !(*reads == Reads::Person && !is_script(kind) && new.0 == Rule::All) {
                desired.push(self.entry_test(kind, *reads));
            }
            desired.extend(self.exception_tests(kind));
            self.sync_tests(index, &own_lists(kind), desired);
            touched.push(index);
        }
        if is_script(kind) {
            if let Ok(index) = self.find(SCRIPT) {
                let mut desired = vec![member("$ev.permissions", FilterOp::In, SCRIPT_KINDS)];
                for permission in SCRIPT_PERMISSIONS {
                    if self.script_all(permission) {
                        desired.extend(self.exception_tests(permission));
                    }
                }
                let mut own: Vec<String> = vec![SCRIPT_KINDS.to_string()];
                for permission in SCRIPT_PERMISSIONS {
                    own.extend(reads(permission).iter().map(|reads| list_name(EXCEPT, permission, *reads)));
                }
                self.sync_tests(index, &own, desired);
                touched.push(index);
            }
        }
        // Read again from now on; and the kind's handlers act.
        for index in &touched {
            if self.list[*index].enabled {
                self.list[*index].checks = self.check(*index)?;
            }
        }
        for index in touched {
            let name = &self.list[index].name;
            let of_kind = *name != SCRIPT || self.script_all(kind);
            if of_kind && !self.list[index].enabled {
                self.enable(index)?;
            }
        }
        Ok(())
    }

    /// The test of a kind's handler on its list of entries.
    fn entry_test(&self, kind: Kind, reads: Reads) -> Test {
        member(reads.word(), FilterOp::In, &list_name(ACCEPT, kind, reads))
    }

    /// The tests on the lists of exceptions of a kind that hold
    /// something.
    fn exception_tests(&self, kind: Kind) -> Vec<Test> {
        let holding = reads(kind).iter().filter(|reads| self.holds(&list_name(EXCEPT, kind, **reads)));
        holding
            .map(|reads| member(reads.word(), FilterOp::NotIn, &list_name(EXCEPT, kind, *reads)))
            .collect()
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

    /// Makes the handler `name` for `event` with `tests` and the action
    /// `accept $ev`, disabled, when there is none.
    fn make(&mut self, name: &str, event: &str, tests: Vec<Test>, made: &mut Vec<String>) -> Result<(), String> {
        if self.exists(name) {
            return Ok(());
        }
        self.can_make(name)?;
        let mut handler = super::Handler::new(name, Handlers::event_named(event)?);
        handler.tests = tests;
        handler.action = Handlers::read_action(name, &["accept".to_string(), "$ev".to_string()])?;
        self.list.push(handler);
        made.push(format!("the handler {name}"));
        Ok(())
    }

    /// Keeps the tests of the handler at `index` that name none of `own`
    /// and those of `desired`, in their places, and adds the rest of
    /// `desired` after them.
    fn sync_tests(&mut self, index: usize, own: &[String], desired: Vec<Test>) {
        let handler = &mut self.list[index];
        let is_own = |test: &Test| matches!(&test.right, Right::List(Listed::Named(name)) if own.contains(name));
        let mut kept: Vec<Test> = Vec::new();
        for test in &handler.tests {
            if !is_own(test) || (desired.contains(test) && !kept.contains(test)) {
                kept.push(test.clone());
            }
        }
        for test in desired {
            if !kept.contains(&test) {
                kept.push(test);
            }
        }
        handler.tests = kept;
    }
}

/// The lists of a kind's own handlers' tests: its lists of entries and
/// of exceptions.
fn own_lists(kind: Kind) -> Vec<String> {
    let lists = reads(kind)
        .iter()
        .flat_map(|reads| [list_name(ACCEPT, kind, *reads), list_name(EXCEPT, kind, *reads)]);
    lists.collect()
}
