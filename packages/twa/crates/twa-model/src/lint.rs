mod claims;
mod not_checked;
mod not_read;
mod project;
mod unread;
mod workflow_init;
mod written;

use crate::entry::{entries, handlers, start};
use crate::library::Library;
use crate::questions::{Asked, Found, Target, found};
use crate::workflow::Workflow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display, Formatter};
use twa_ir::effect::Read;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Line, Name};
use twa_ir::questions::{Caller, touched};
use twa_ir::values::Engine;
use twa_php::bind::{Bind, Global, Made};
use twa_php::index::Index;
use twa_php::index::source::Origin;

use claims::{Claimed, Claims};
use unread::Seen;
use written::written;

pub use not_checked::NotChecked;
pub use not_read::NotRead;
pub use project::{ProjectReport, lint_class, lint_project};

const MADE: char = '{';
const QUERY: &str = "query";
const INVOKE: &str = "__invoke";
const SDK: &str = "temporal/sdk";
const PACKAGES: &str = "vendor/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub construct: String,
    pub reason: &'static str,
    pub message: &'static str,
    pub file: Name,
    pub line: Line,
    pub chain: Vec<Name>,
    pub unknown: Option<Name>,
}

pub struct Report {
    pub findings: Vec<Finding>,
    pub not_read: Vec<NotRead>,
}

struct Places<'a> {
    bind: &'a Bind<'a>,
    asked: &'a Asked,
    claimed: Claimed<'a>,
}

enum Owner {
    Project(Name),
    Package,
    Sdk,
    Made,
}

pub fn lint(index: &Index, workflow: &Workflow) -> Report {
    let bind = Bind::new(index, &Library);
    let main = start(&bind, workflow);
    let [signals, updates] = workflow.messages();
    let handlers = handlers(&bind, &[signals, updates, (QUERY, &workflow.queries)]);
    let entries = entries(&bind, workflow, main, &handlers);
    let functions: Vec<_> = handlers.iter().map(|handler| handler.function).collect();
    let queries: Vec<_> = handlers.iter().filter(|handler| handler.kind == QUERY).map(|handler| handler.function).collect();
    let mut engine = Engine::new(&bind, &entries);
    let asked = Asked::new(&mut engine, main, &functions, &queries);
    let seen = engine.ask(Seen::new(&bind));
    let claims = engine.ask(Claims::default());
    let places = Places { bind: &bind, asked: &asked, claimed: Claimed { claims, asked: &asked, links: engine.links() } };
    let mut findings: BTreeMap<_, _> = workflow_init::found(index, workflow).into_iter().map(|finding| (finding.place(), finding)).collect();
    let changed: BTreeSet<_> = touched(&asked.bound).into_iter().filter(|touched| touched.is_changed).map(|touched| touched.name).collect();
    let globals = |name: &str| global(name, &|class, field| !changed.contains(name) && index.class(class).is_ok_and(|class| index.has_writer(&class, field)));
    let is_package = |context| matches!(places.owner(context), Owner::Package);
    let found = found(&asked, &globals, &|target| foreign(&bind, workflow, target), &is_package);
    for finding in found.into_iter().filter_map(|found| places.finding(found)) {
        let known = findings.entry(finding.place()).or_insert_with(|| finding.clone());
        let rank = |finding: &Finding| (finding.unknown.is_some(), finding.chain.len());
        if rank(&finding) < rank(known) {
            *known = finding;
        }
    }

    Report { findings: findings.into_values().collect(), not_read: not_read::of(&places, &seen, engine.links()) }
}

impl Finding {
    fn place(&self) -> (Name, Line, String) {
        (self.file.clone(), self.line, self.construct.clone())
    }
}

impl Display for Finding {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self { construct, reason, message, file, line, unknown, .. } = self;
        let possible = if unknown.is_some() { "possible " } else { "" };
        let through = unknown.as_ref().map(|unknown| format!(" through {unknown}")).unwrap_or_default();

        write!(formatter, "{file}:{line}: {possible}{reason}: {construct}{through}. {message}")
    }
}

fn global(name: &str, is_given: &dyn Fn(&str, &str) -> bool) -> Option<(String, Option<Read>)> {
    match Global::of(name) {
        Some(Global::Constant(_) | Global::File(_) | Global::ErrorHandler | Global::SavedErrorHandlers) => None,
        Some(Global::Field { class, name }) => Some((format!("{class}::${name}"), is_given(&class, &name).then_some(Read::Environment))),
        Some(Global::Variable { name, .. }) => Some((format!("static ${name}"), None)),
        None if name.starts_with('_') => Some((format!("${name}"), Some(Read::Environment))),
        None => Some((format!("global ${name}"), Some(Read::Environment))),
    }
}

fn foreign(bind: &Bind<'_>, workflow: &Workflow, target: &Target) -> Option<String> {
    let class = workflow.class.name();
    let (owner, method) = match target {
        Target::Object(owner) => (owner.clone(), INVOKE.into()),
        Target::Function(function) => match bind.made(*function)? {
            Made::Scoped { scope, .. } => {
                let method = bind.index.routine(bind.source(*function)).routine.name.clone();
                bind.index.class(&scope.class).ok()?.method(&method).ok()??;

                (scope.class.clone(), method)
            }
            _ => return None,
        },
    };

    (!owner.eq_ignore_ascii_case(class) && !owner.is_empty()).then(|| format!("{owner}::{method}()"))
}

impl Places<'_> {
    fn finding(&self, found: Found) -> Option<Finding> {
        let Found { context, line, construct, reason, message, is_of_process, unknown } = found;
        let mut way = self.asked.ways.to(context)?;
        way.push(Caller { context, line, unknown: None });
        let construct = written(self.bind, self.asked.bound.routine(context).key.function, line, construct);
        while matches!(self.owner(way.last()?.context), Owner::Made) {
            way.pop();
        }
        let construct = match self.owner(way.last()?.context) {
            Owner::Project(_) => construct,
            Owner::Package if !is_of_process => format!("{construct} in {}()", self.asked.bound.routine(way.last()?.context).routine.name),
            Owner::Package | Owner::Sdk | Owner::Made => return None,
        };
        let (last, file) = way.iter().rev().find_map(|caller| match self.owner(caller.context) {
            Owner::Project(path) => Some((caller, path)),
            _ => None,
        })?;
        let chain = way.iter().filter(|caller| matches!(self.owner(caller.context), Owner::Project(_) | Owner::Package));
        let chain = chain.filter_map(|caller| self.title(caller.context)).collect();

        let unknown = way.iter().find_map(|caller| caller.unknown.clone()).or(unknown).or_else(|| self.claimed.of_finding(&way, &construct));

        Some(Finding { construct, reason, message, file, line: last.line, chain, unknown })
    }

    fn title(&self, context: ContextId) -> Option<Name> {
        let own = self.asked.bound.routine(context);
        let function = self.bind.source(own.key.function);
        let unit = self.bind.index.unit_with(function)?;
        let name = &own.routine.name;

        match unit.classes.iter().find(|class| class.methods.contains(&function)) {
            Some(class) => (!class.is_anonymous).then(|| format!("{}::{name}", class.name).into()),
            None => (!name.starts_with(MADE)).then(|| name.clone()),
        }
    }

    fn owner(&self, context: ContextId) -> Owner {
        let function = self.bind.source(self.asked.bound.routine(context).key.function);
        let Some(unit) = self.bind.index.unit_with(function) else { return Owner::Made };
        match &unit.origin {
            Origin::Project => Owner::Project(unit.path.clone()),
            Origin::Package(package) if &*package.name != SDK => Owner::Package,
            Origin::Library if unit.path.strip_prefix(PACKAGES).is_some_and(|path| !path.starts_with(SDK)) => Owner::Package,
            Origin::Package(_) | Origin::Library => Owner::Sdk,
        }
    }
}
