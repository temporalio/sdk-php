use super::arguments::Supplied;
use super::body::{Body, Call, Condition, DefaultValue, Hit, MethodName, Place, Receiver};
use super::file::evaluate;
use super::index::{Index, Target};
use super::lost_message::{lost_messages, message_methods};
use super::stale_lock::stale_locks;
use super::unbound_handler;
use super::{Finding, dropped_promise, replay};
use crate::error::{Result, caught};
use crate::project::Project;
use crate::sdk::accept_sdk;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

pub(super) struct Visit<'a> {
    workflow: &'a str,
    pub(super) receiver: Option<String>,
    pub(super) body: Rc<Body>,
    pub(super) chain: Vec<String>,
    given: Supplied,
}

#[derive(Default)]
struct Reached {
    hits: Vec<Hit>,
    targets: Vec<(Target, Supplied)>,
}

pub(crate) fn lint_class(project: &Project, workflow: &str) -> Result<Vec<Finding>> {
    project.declared_once(workflow)?;
    accept_sdk(project)?;
    let directory = &project.directory;
    let mut index = Index { project, directory, units: HashMap::new(), members: HashMap::new(), functions: HashMap::new(), parsed: HashSet::new() };
    index.read_function_files()?;
    let mut queue = VecDeque::new();
    let mut seen = HashSet::new();
    for body in index.roots(workflow)? {
        queue.push_back(Visit { workflow, receiver: Some(workflow.to_string()), chain: vec![body.name.clone()], body, given: Supplied::default() });
    }
    let mut findings = vec![];
    let mut reported = HashSet::new();
    while let Some(visit) = queue.pop_front() {
        let defaults = visit.defaults();
        if !seen.insert((
            visit.receiver.clone(),
            visit.given.case.clone(),
            visit.given.side_effect,
            visit.body.owner.clone(),
            visit.body.name.clone(),
            defaults.iter().map(|default| default.index).collect::<Vec<_>>(),
        )) {
            continue;
        }
        let Reached { mut hits, targets } = reached(&mut index, &visit, &defaults)?;
        hits.sort_by_key(|hit| hit.place.start);
        let file = &visit.body.file;
        for Hit { construct, reason, place } in hits {
            if reported.insert((file.clone(), place.line, construct.clone())) {
                let Place { line, column, start, end } = place;
                findings.push(Finding { construct, reason: reason.into(), file: file.clone(), line, column, start, end, chain: visit.chain.clone() });
            }
        }
        for ((receiver, body), given) in targets {
            let mut chain = visit.chain.clone();
            chain.push(body.name.clone());
            queue.push_back(Visit { workflow, receiver, body, chain, given });
        }
    }
    let unsafe_data = caught(|| {
        let handlers = message_methods(project, workflow)?;
        Ok([lost_messages(project, workflow, &handlers)?, stale_locks(project, workflow, &handlers)?].concat())
    });
    for finding in unsafe_data.unwrap_or_default() {
        let source = std::fs::read(directory.join(&finding.file))?;
        let line = source[..finding.start as usize].rsplit(|&byte| byte == b'\n').next().unwrap_or_default();
        findings.push(Finding { column: line.len() as u32 + 1, ..finding });
    }

    Ok(findings)
}

impl Visit<'_> {
    fn defaults(&self) -> Vec<&DefaultValue> {
        self.body.defaults.iter().filter(|default| default.index >= self.given.count && !self.given.names.contains(&default.name)).collect()
    }

    fn takes(&self, condition: &Condition) -> bool {
        match condition {
            Condition::Cases(cases, default) => self.given.case.as_ref().is_none_or(|case| cases.contains(case) != *default),
            Condition::ReturnedClosure => !self.given.side_effect,
        }
    }
}

fn reached(index: &mut Index, visit: &Visit, defaults: &[&DefaultValue]) -> Result<Reached> {
    let mut reached = Reached { hits: visit.body.hits.iter().chain(defaults.iter().flat_map(|default| &default.hits)).cloned().collect(), targets: vec![] };
    let mut calls: VecDeque<_> = defaults.iter().flat_map(|default| &default.calls).chain(&visit.body.calls).collect();
    while let Some(call) = calls.pop_front() {
        reached.hits.extend(replay::judge(index, visit, call)?.cloned());
        match call {
            Call::Effect | Call::Return(..) | Call::Replayed(..) => {}
            Call::Guard { branches, .. } => {
                for nested in branches.iter().rev() {
                    calls.push_front(nested);
                }
            }
            Call::Branch { condition, hits, calls: nested } => {
                if visit.takes(condition) {
                    reached.hits.extend_from_slice(hits);
                    calls.extend(nested);
                }
            }
            Call::Function { given, name, fallback, callbacks, writes, reason, place } => match index.functions.get(name) {
                Some(function) => reached.targets.push(((None, function.clone()), given.clone())),
                None => {
                    for callback in callbacks.iter().rev() {
                        calls.push_front(callback);
                    }
                    reached.hits.extend_from_slice(writes);
                    let construct = format!("{}()", fallback.as_deref().unwrap_or(name));
                    reached.hits.extend(reason.map(|reason| Hit { construct, reason, place: *place }));
                }
            },
            Call::External { class, hit } => {
                if index.unit(class)?.is_none() {
                    reached.hits.push(hit.clone());
                }
            }
            Call::Promise { stub, hit } => reached.hits.extend(dropped_promise::judge(index, visit, stub, hit)?.cloned()),
            Call::Handler(callback) => {
                reached.hits.extend(unbound_handler::unbound(index, visit.workflow, visit.receiver.as_deref(), visit.body.owner.as_deref(), callback)?);
            }
            Call::Method { given, receiver, name } => {
                reached.targets.extend(called(index, visit, receiver, name)?.into_iter().map(|target| (target, given.clone())));
            }
        }
    }

    Ok(reached)
}

fn called(index: &mut Index, visit: &Visit, kind: &Receiver, name: &MethodName) -> Result<Vec<Target>> {
    let (receiver, owner) = (visit.receiver.as_deref(), visit.body.owner.as_deref());
    let resolved;
    let name = match name {
        MethodName::Known(name) => name.as_str(),
        MethodName::Late(expr) => {
            resolved = receiver.and_then(|class| evaluate(index.project, expr, class, 0));
            resolved.as_ref().and_then(|value| value.as_str()).unwrap_or("*")
        }
    };
    if name != "*" {
        return Ok(index.target(receiver, owner, kind, name)?.into_iter().collect());
    }
    let class = match (kind, receiver) {
        (Receiver::Class(class), _) => Some(class.clone()),
        (Receiver::Property(key), Some(owner)) => index.property(owner, key)?.flatten(),
        _ => visit.receiver.clone(),
    };
    let mut targets = vec![];
    for unit in class.map_or(Ok(vec![]), |class| index.lineage(&class))? {
        for method in unit.methods.iter().map(|body| &body.method).chain(unit.adaptations.keys()).filter(|method| !method.starts_with('$')) {
            targets.extend(index.target(receiver, owner, kind, method)?);
        }
    }

    Ok(targets)
}
