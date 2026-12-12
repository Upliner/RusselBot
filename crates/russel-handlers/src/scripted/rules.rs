//! The auto-accept rules as handlers and their parameters: `perms
//! autoaccept`, `perms revoke` and the rule lines of `perms status` are a
//! short form over them, as `autoreply` is over the handler `autoreply`.
//! A kind's rule and exceptions are read off its handler and the sets
//! among its parameters, changed as `perms::Rules` changes them, and
//! written back as a shape: the handler a rule needs, made with its
//! parameters when there is none, the entries of its filter that name the
//! kind's own parameters, and what those hold. An entry that names no
//! parameter of the kind, and every other part of a handler, is the
//! operator's and is left as it is. A rule goes with its handler, and
//! makes no global.
//!
//! A kind has one handler. The four script permissions share
//! `accept-script`, whose entries are no part of its filter: its action
//! builds the set of permissions to grant, with an `if` block for each
//! whose condition is the permission's entries, and grants what it holds
//! and what RLV grants (see "The action of accept-script").

use super::{Command, Entry as Part, Expr, Handlers, Home, Is, Left, ListSide, Listed, Right, Step, Test, VarPlace, Vars, Word};
use russel_core::control::{FilterOp, PermsRequest};
use russel_core::events::{self, Type, Value};
use russel_core::perms::{self, Entry, Kind, Rule, Rules};
use std::sync::Arc;

/// The handler of the script permissions.
const SCRIPT: &str = "accept-script";

/// The script permissions, which share the event `request:script`.
const SCRIPT_PERMISSIONS: [Kind; 4] = [Kind::Anim, Kind::Attach, Kind::Controls, Kind::Camera];

/// What an entry of a rule's handler reads of a request: each has a set
/// of entries and a set of exceptions of its own.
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

    /// The type of the set's elements: what an entry is kept as in it.
    fn ty(self) -> Type {
        match self {
            Reads::Person => Type::Avatar,
            Reads::Sender => Type::Object,
            Reads::Group => Type::Group,
            Reads::Experience => Type::Experience,
        }
    }

    /// The name of its set, without the prefixes.
    fn set_name(self) -> &'static str {
        match self {
            Reads::Person => "avatars",
            Reads::Sender => "objects",
            Reads::Group => "groups",
            Reads::Experience => "experiences",
        }
    }
}

/// What the entries of a kind read, each with sets of its own.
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

/// The parameter of a set of entries or, with `except`, of exceptions:
/// `avatars`, `except_objects`, and in `accept-script`, which four kinds
/// share, `anim_avatars` and `anim_except_objects`.
fn set_name(kind: Kind, except: bool, reads: Reads) -> String {
    let except = if except { "except_" } else { "" };
    match is_script(kind) {
        true => format!("{kind}_{except}{}", reads.set_name()),
        false => format!("{except}{}", reads.set_name()),
    }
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

fn member(left: &str, op: FilterOp, param: &str) -> Test {
    let list = ListSide {
        list: Listed::Var {
            home: Home::Params,
            name: param.to_string(),
        },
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

/// The entries a kind's handler is made with and that the short form
/// never removes: an invitation that costs nothing.
fn fixed(kind: Kind) -> Vec<Part> {
    match kind {
        Kind::Group => vec![Part::Test(written("$ev.fee", FilterOp::Eq, "0"))],
        _ => Vec::new(),
    }
}

/// The entry on the kind's sets of entries: one of them holds the
/// request's sender, object, group or experience.
fn entry_on_sets(kind: Kind) -> Part {
    let mut tests = Vec::new();
    for reads in reads(kind) {
        tests.push(member(reads.word(), FilterOp::In, &set_name(kind, false, *reads)));
    }
    any_of(tests)
}

/// The entry on one set of exceptions: the request's value is not in it.
/// For a kind an object can ask for, a request with no avatar behind it,
/// from a group's object or one whose owner the grid has not confirmed,
/// passes a set of avatars.
fn entry_on_exceptions(kind: Kind, reads: Reads) -> Part {
    let mut tests = Vec::new();
    if reads == Reads::Person && from_objects(kind) {
        tests.push(test(reads.word(), FilterOp::Is, Right::Is(Is::Null)));
    }
    tests.push(member(reads.word(), FilterOp::NotIn, &set_name(kind, true, reads)));
    any_of(tests)
}

/// Whether one of the tests of an entry reads one of the parameters
/// `sets`.
fn names_any(part: &Part, sets: &[String]) -> bool {
    let named = |test: &&Test| sets.iter().any(|set| test.reads(Home::Params, set));
    part.tests().iter().any(named)
}

/// The kind's sets of entries.
fn entry_sets(kind: Kind) -> Vec<String> {
    reads(kind).iter().map(|reads| set_name(kind, false, *reads)).collect()
}

/// The kind's own sets: its sets of entries and of exceptions.
fn own_sets(kind: Kind) -> Vec<String> {
    let sets = reads(kind)
        .iter()
        .flat_map(|reads| [set_name(kind, false, *reads), set_name(kind, true, *reads)]);
    sets.collect()
}

/// The entries of a rule: none for `all`.
fn entries_of(rule: &Rule) -> &[Entry] {
    match rule {
        Rule::All => &[],
        Rule::List(entries) => entries,
    }
}

/// The condition of the `if` block of a script permission in the action
/// of `accept-script`: the request asks for it, and where the rule is not
/// `all` the sender is in its sets, and it is in none of the exceptions
/// that hold something, each written as `entry_on_exceptions` gives it.
fn script_condition(kind: Kind, all: bool, exceptions: &[Reads]) -> String {
    let mut parts = vec![format!("$ev.permissions contains {kind}")];
    let bracket = |part: Part| match part {
        Part::Test(test) => test.to_string(),
        Part::Expression(expr) => format!("( {expr} )"),
    };
    if !all {
        parts.push(bracket(entry_on_sets(kind)));
    }
    parts.extend(exceptions.iter().map(|reads| bracket(entry_on_exceptions(kind, *reads))));
    parts.join(" and ")
}

/// The test an `if` block of a script permission opens with.
fn asks_for(kind: Kind) -> String {
    format!("$ev.permissions contains {kind}")
}

/// The `if` block of the permission `kind` among `steps`, before the line
/// that grants: its condition.
fn script_block(steps: &[Step], kind: Kind) -> Option<&Expr> {
    let opening = asks_for(kind);
    steps.iter().take_while(|step| !grants(step)).find_map(|step| match &step.command {
        Command::If { branches, .. } => branches
            .first()
            .map(|(condition, _)| condition)
            .filter(|condition| condition.tests().first().is_some_and(|test| test.to_string() == opening)),
        _ => None,
    })
}

/// Whether a step is the short form's last line, `accept $ev
/// $locals.grant`: what follows it is the operator's.
fn grants(step: &Step) -> bool {
    match &step.command {
        Command::Accept {
            request: Word::Ev(path),
            kinds,
        } if path.is_empty() => {
            matches!(&kinds[..], [Word::Var { home: Home::Locals, name, .. }] if name == "grant")
        }
        _ => false,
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
    params: Vars,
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
                Ok(made) => self
                    .log
                    .get_mut()
                    .push(format!("the config's rule for {kind} made {}", made.join(", "))),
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

    /// The rule lines of `perms status`, read off the handlers and their
    /// parameters,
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

    /// The handler the rule of `kind` needs, when it is disabled.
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

    /// Whether the handler at `index` has the parameter `name`, and it
    /// holds something.
    fn holds(&self, index: usize, name: &str) -> bool {
        let param = self.list[index].params.get(name);
        param.is_some_and(|param| !param.values().is_empty())
    }

    /// The entries the sets of entries or, with `except`, of exceptions
    /// of a kind hold, in the order of the first set that holds each:
    /// none without its handler.
    fn entries_in(&self, except: bool, kind: Kind) -> Vec<Entry> {
        let mut entries = Vec::new();
        let Some(index) = self.handler_of(kind) else {
            return entries;
        };
        for reads in reads(kind) {
            let Some(set) = self.list[index].params.get(&set_name(kind, except, *reads)) else {
                continue;
            };
            for value in set.values() {
                let entry = match value {
                    Value::Name(key) => Entry::Name {
                        key: key.clone(),
                        shown: set.written(key).to_string(),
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

    /// The rule and the exceptions of a kind as its handler and its
    /// parameters hold them: `all` where the handler has no entry on the
    /// kind's sets of entries.
    fn read_rule(&self, kind: Kind) -> Shape {
        let sets = entry_sets(kind);
        let names = |test: &&Test| sets.iter().any(|set| test.reads(Home::Params, set));
        // A script permission's entries are in the condition of its `if`
        // block, and with no such block the action grants it nothing.
        let all = self.handler_of(kind).is_some_and(|index| match is_script(kind) {
            true => script_block(&self.list[index].action, kind).is_some_and(|condition| !condition.tests().iter().any(names)),
            false => !self.list[index].filter.iter().any(|part| names_any(part, &sets)),
        });
        let rule = match all {
            true => Rule::All,
            false => Rule::List(self.entries_in(false, kind)),
        };
        (rule, self.entries_in(true, kind))
    }

    /// Brings the handler of a kind and its parameters from the rule
    /// `old` to the rule `new`, and enables the handler. Returns what was
    /// made. When one of them refuses, nothing changes.
    fn write_rule(&mut self, kind: Kind, old: &Shape, new: &Shape) -> Result<Vec<String>, String> {
        let kept: Vec<Kept> = self
            .list
            .iter()
            .map(|handler| Kept {
                name: handler.name.clone(),
                params: handler.params.clone(),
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
            self.list.retain(|handler| kept.iter().any(|kept| kept.name == handler.name));
            for (handler, kept) in self.list.iter_mut().zip(kept) {
                handler.params = kept.params;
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
            return Ok(());
        }
        // The handler, made with every set its kinds keep entries and
        // exceptions in: for `accept-script` those of the four
        // permissions. A set that is gone is made again.
        let fresh = self.make(&name, &event_of(kind), fixed(kind), made)?;
        let index = self.find(&name)?;
        let with = match is_script(kind) {
            true => SCRIPT_PERMISSIONS.to_vec(),
            false => vec![kind],
        };
        for of in &with {
            for reads in reads(*of) {
                for except in [false, true] {
                    self.ensure_set(index, &set_name(*of, except, *reads), reads.ty(), !fresh, made)?;
                }
            }
        }
        match entries_of(&new.0) {
            [] => {
                for reads in reads(kind) {
                    self.list[index].params.empty(&set_name(kind, false, *reads));
                }
            }
            entries => self.change_entries(index, false, kind, entries_of(&old.0), entries),
        }
        self.change_entries(index, true, kind, &old.1, &new.1);
        // The entries of its filter on the kind's sets; for the script
        // permissions the action, whose other permissions keep their
        // rules, which for a new `accept-script` are empty lists.
        match is_script(kind) {
            true => {
                let all: Vec<bool> = SCRIPT_PERMISSIONS
                    .iter()
                    .map(|of| match *of == kind {
                        true => new.0 == Rule::All,
                        false => !fresh && self.read_rule(*of).0 == Rule::All,
                    })
                    .collect();
                self.write_script_action(index, &all, fresh)?;
            }
            false => self.sync_entries(index, kind, new.0 == Rule::All),
        }
        // Read again from now on; and the handler acts.
        match self.list[index].enabled {
            true => self.list[index].checks = self.check(index)?,
            false => drop(self.enable(index)?),
        }
        Ok(())
    }

    /// Gives the handler at `index` the entries of `kind` that its rule,
    /// `all` or a list, and its sets of exceptions as they hold now ask
    /// for: they keep their places, the others of the kind go, and those
    /// it had not are added at the end. The entries of other kinds and
    /// the operator's stay.
    fn sync_entries(&mut self, index: usize, kind: Kind, all: bool) {
        let mut desired = Vec::new();
        if !all {
            desired.push(entry_on_sets(kind));
        }
        for reads in reads(kind) {
            if self.holds(index, &set_name(kind, true, *reads)) {
                desired.push(entry_on_exceptions(kind, *reads));
            }
        }
        let own = own_sets(kind);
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

    /// Writes the action of `accept-script` at `index` as "The action of
    /// accept-script" has it, with `all` the rules of the four script
    /// permissions that are `all`, and the exceptions their sets hold now.
    /// The lines after the last of the short form's are the operator's and
    /// are kept; where there is none, the operator's action follows the
    /// short form's lines whole, but in a handler just made.
    fn write_script_action(&mut self, index: usize, all: &[bool], fresh: bool) -> Result<(), String> {
        let mut lines = vec!["local grant type set<RequestKind>".to_string()];
        for (kind, all) in SCRIPT_PERMISSIONS.iter().zip(all) {
            let held: Vec<Reads> = reads(*kind)
                .iter()
                .copied()
                .filter(|reads| self.holds(index, &set_name(*kind, true, *reads)))
                .collect();
            lines.push(format!("if {}", script_condition(*kind, *all, &held)));
            lines.push(format!("  local grant add {kind}"));
            lines.push("end if".to_string());
        }
        lines.extend(
            [
                "if $locals.grant is empty",
                "  return",
                "end if",
                "for kind in $ev.granted",
                "  local grant add $locals.kind",
                "end for",
                "accept $ev $locals.grant",
            ]
            .map(String::from),
        );
        let handler = &self.list[index];
        let theirs: &[Step] = match (fresh, handler.action.iter().position(grants)) {
            (true, _) => &[],
            (false, Some(at)) => &handler.action[at + 1..],
            (false, None) => &handler.action,
        };
        lines.extend(theirs.iter().flat_map(Step::lines));
        let action = Handlers::read_action(&handler.name, &[lines.join("\n")])?;
        self.list[index].action = Arc::from(action);
        Ok(())
    }

    /// The parameter `name` of the handler at `index`, a set of `ty`,
    /// made when there is none; `again` says that one made is noted, as
    /// one that was gone.
    fn ensure_set(&mut self, index: usize, name: &str, ty: Type, again: bool, made: &mut Vec<String>) -> Result<(), String> {
        let handler = &mut self.list[index];
        let place = VarPlace::Params(&handler.name);
        if handler.params.ensure_set(place, name, ty)? && again {
            made.push(format!("the parameter {name} of {}", handler.name));
        }
        Ok(())
    }

    /// Takes out of the sets of entries or, with `except`, of exceptions
    /// of the handler at `index` the entries of `old` that `new` has not,
    /// and adds those of `new` that `old` had not: a name to the set of
    /// avatars, a UUID to every set.
    fn change_entries(&mut self, index: usize, except: bool, kind: Kind, old: &[Entry], new: &[Entry]) {
        let params = &mut self.list[index].params;
        for reads in reads(kind) {
            let set = set_name(kind, except, *reads);
            let value = |entry: &Entry| match entry {
                Entry::Name { .. } if *reads != Reads::Person => None,
                entry => events::read(reads.ty(), &entry.to_string()).ok(),
            };
            for entry in old.iter().filter(|entry| !new.contains(entry)) {
                if let Some(value) = value(entry) {
                    params.remove_value(&set, &value);
                }
            }
            for entry in new.iter().filter(|entry| !old.contains(entry)) {
                if let Some(value) = value(entry) {
                    params.insert(&set, value, &entry.to_string());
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
        handler.action = Handlers::read_action(name, &["accept".to_string(), "$ev".to_string()])?.into();
        self.list.push(handler);
        made.push(format!("the handler {name}"));
        Ok(true)
    }
}
