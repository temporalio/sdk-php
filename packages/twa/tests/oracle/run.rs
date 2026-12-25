use super::host::{Host, Launch, State, both, canceled, is_answered};
use crate::api::given::{APPLICATION_FAILURE, CHILD_EXISTS, Given};
use crate::ast::{ClassKind, Hint, Node};
use crate::check::with_checks;
use crate::checks::{self, Facts, finishes_after_cancel, starts};
use crate::compiler::CANCEL_EXTERNAL;
use crate::error::{Action, Error, Result};
use crate::model::{self, Model, Outcome, Step, sorted};
use crate::options::{Arguments, ModelOptions, Standard};
use crate::project::Project;
use crate::report;
use crate::rules::{self, Check, Expression, Failure, Names, Test, Verdict};
use crate::state::{FINISHED, Operation, SENT_SIGNAL, equal, truth, values};
use crate::tla;
use crate::types::Types;
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use std::cell::OnceCell;
use std::collections::{HashMap, VecDeque};

pub const PATHS: usize = 20000;

pub struct Exploration {
    pub paths: usize,
    pub outcomes: Vec<Outcome>,
    pub results: IndexMap<String, Vec<Value>>,
}

struct Task {
    status: String,
    batch: Vec<Value>,
    commands: Vec<Value>,
    lost: bool,
    owes: bool,
    cut: bool,
    quiet: bool,
    waits: bool,
}

#[derive(Default)]
struct Progress {
    failure: Option<(usize, Option<usize>, Vec<Step>)>,
    values: Vec<String>,
    is_lost_by_the_sdk: bool,
    witnessed: bool,
}

impl Progress {
    fn is_better_than(&self, other: &Self) -> bool {
        let order = |progress: &Self| progress.failure.as_ref().map(|(index, ..)| (progress.is_lost_by_the_sdk, *index));

        order(self).is_some_and(|new| order(other).is_none_or(|old| new < old))
    }
}

#[derive(Default)]
struct Watch {
    progress: Progress,
    reached: bool,
    pending: bool,
    before: bool,
}

struct Explorer<'a> {
    host: Host,
    project: &'a Project,
    class: &'a str,
    model: OnceCell<Option<Model>>,
    options: &'a ModelOptions,
    signals: Vec<Value>,
    updates: Vec<Value>,
}

pub fn run(project: &Project, class: &str, options: &ModelOptions, limit: usize) -> Result<Vec<Outcome>> {
    let options = &with_checks(options)?;
    if let Some(name) = options.invariants.keys().chain(options.properties.keys()).next() {
        return Err(Error::Project(format!("The run engine does not check the formula {name}. Write it as a rule.")));
    }
    let world = explore(project, class, options, limit)?;
    let mut outcomes = world.outcomes;
    for (_, case) in model::narrowed(&ModelOptions { results: world.results, ..options.clone() })? {
        outcomes.extend(search(project, class, &case, options, limit)?.outcomes);
    }
    let positions = Model::convert(project, class, options).map(|model| model.positions).unwrap_or_default();
    for step in outcomes.iter_mut().flat_map(|outcome| &mut outcome.trace) {
        let commands = step.commands.as_array().into_iter().flatten().map(|command| model::located(command.clone(), &positions)).collect();
        step.commands = sorted(Value::Array(commands));
    }
    model::sort(&mut outcomes, &options.rules.keys().cloned().collect::<Vec<_>>());
    if options.is_without_failures() {
        starts::undetermined_without_failures(&mut outcomes);
    }

    Ok(outcomes)
}

pub fn explore(project: &Project, class: &str, options: &ModelOptions, limit: usize) -> Result<Exploration> {
    project.concrete(class)?;
    let mut reserved: IndexSet<&str> = "state batch Null Opaque Int Nat Seq Len Append Head Tail SubSeq SelectSeq IsFiniteSet Cardinality Print PrintT Assert \
        JavaTime TLCGet TLCSet Permutations SortSeq ToString RandomElement Any TLCEval BOOLEAN STRING TRUE FALSE Uninitialized \
        Program Condition Handler Validator Results Errors Heap PhpErrors Tuples Signals Updates MaxMessages BatchSize Cancellable LostAttempts Cut"
        .split_whitespace()
        .collect();
    reserved.extend(tla::KEYWORDS.split_whitespace());
    let module = model::module_name(class);
    reserved.insert(&module);
    for module in [include_str!("../../src/specification.tla"), include_str!("../../runtime/PhpValues.tla"), include_str!("../../runtime/Values.tla")] {
        reserved.extend(module.lines().filter(|line| line.contains("==") && !line.starts_with(' ')).filter_map(|line| line.split([' ', '(']).next()));
    }
    for name in options.rules.keys() {
        if let Some(base) = model::rule_of(name, &options.rules) {
            return Err(model::name_in_use(name, &format!("the rule {base} defines it")));
        }
        if reserved.contains(name.as_str()) {
            return Err(model::name_in_use(name, model::owner(name)));
        }
    }
    search(project, class, options, options, limit)
}

fn search(project: &Project, class: &str, options: &ModelOptions, world: &ModelOptions, limit: usize) -> Result<Exploration> {
    if options.batch_size == 0 {
        return Err(Error::Project("The option batchSize must be 1 or more.".into()));
    }
    if matches!(&options.arguments, Arguments::Named(tuples) if tuples.is_empty()) {
        return Err(Error::Project("The arguments have no tuple.".into()));
    }
    let rules = options.rules.iter().filter(|(_, rule)| rule.given.is_none()).map(|(name, rule)| (name.clone(), rule.clone())).collect();
    let arguments = php_arguments(project, class, options)?;
    let host = Host::start_with_flags(&project.directory, class, arguments.clone(), &options.flags)?;
    let description = &host.description;
    let workflow = project.workflow(class)?;
    let registrations = project.registrations(class)?;
    let named = |kind, given: Vec<&String>| workflow.messages(&registrations, kind, given).into_iter().map(String::from).collect::<Vec<String>>();
    let signals = named("signal", options.signals.keys().collect());
    let updates = named("update", options.updates.keys().collect());
    let queries = named("query", model::asked_queries(&json!(options.rules.values().map(|rule| &rule.kind).collect::<Vec<_>>())).iter().collect());
    for (kind, names) in [("signal", &signals), ("update", &updates)] {
        let messages = if kind == "signal" { &options.signals } else { &options.updates };
        for name in messages.keys() {
            if description.queries.contains(name) || !names.contains(name) {
                return Err(Error::missing(&format!("the option {kind}s"), kind, name, names.iter().map(String::as_str).collect()));
            }
        }
    }
    let fields: Vec<String> = description.properties.as_object().map_or(vec![], |fields| fields.keys().cloned().collect());
    let messages: Vec<String> = signals.iter().chain(&updates).cloned().collect();
    let bounded = options.max_operations.is_some();
    let standard = options.standard == Standard::Switch(true);
    let types = Types::new(project, options);
    let names_with = |operations| names(class, operations, &types, &fields, &messages, &updates, &queries);
    let signal_names: Vec<&str> = signals.iter().map(String::as_str).collect();
    let update_names: Vec<&str> = updates.iter().map(String::as_str).collect();
    let compiled = Names { undelivered: rules::undelivered(&signal_names, &update_names, options), ..names_with(None) };
    let mut checks = rules::compile(&rules, &compiled, bounded)?;
    let queried = rules::queried(&checks).into_iter().cloned().collect();
    let first = checks.len();
    let standard_checks = |operations| {
        let checks = checks::standard(&Facts { operations, bounded, cancellable: options.cancellable, ..Facts::default() });
        if let Some(error) = model::standard_in_use(world.rules.keys(), checks.iter().map(|check| (&check.name, &check.definition))) {
            return Err(error);
        }
        Ok(checks)
    };
    if standard {
        checks.extend(standard_checks(vec![])?);
    }

    let memory = options.memory.unwrap_or(model::MEMORY);
    let mut explorer = Explorer {
        signals: messages_of("signal", &options.signals),
        updates: messages_of("update", &options.updates),
        host,
        project,
        class,
        model: OnceCell::new(),
        options,
    };
    explorer.host.queries = queried;
    let mut progress: Vec<Progress> = checks.iter().map(|_| Progress::default()).collect();
    let mut seen = IndexSet::new();
    let mut signals = IndexSet::new();
    let mut defaults: IndexMap<String, Vec<Value>> = IndexMap::new();
    let mut stack = vec![vec![]];
    let (mut paths, mut cut, mut stop, mut repeats, mut waits) = (0, None, None, None, None);
    let endless = model::endless(project, class)?;
    while let Some(prefix) = stack.pop() {
        if paths == limit {
            stop = Some(format!("The search stops after {limit} paths."));
            break;
        }
        explorer.host.restart()?;
        let mut watches: Vec<Watch> = checks.iter().map(|_| Watch::default()).collect();
        let mut path = vec![];
        let (node, mut enabled) = explorer.node(vec![], vec![])?;
        visit(&checks, &mut watches, &mut path, node, &explorer.host.state);
        for (batch, replay) in prefix {
            explorer.host.replay = replay;
            let (node, next) = explorer.step(batch)?;
            visit(&checks, &mut watches, &mut path, node, &explorer.host.state);
            enabled = next;
        }
        let mut full = false;
        while let Some((batch, others)) = enabled.split_first() {
            if !others.is_empty() {
                let done: Vec<_> = path[1..]
                    .iter()
                    .map(|node| {
                        let values = node.commands.iter().filter(|c| c["command"] == "SideEffect").map(|c| c["value"].clone()).collect();
                        (node.batch.clone(), Some(values))
                    })
                    .collect();
                stack.extend(others.iter().rev().map(|other| [done.clone(), vec![(other.clone(), None)]].concat()));
            }
            let (node, next) = explorer.step(batch.clone())?;
            visit(&checks, &mut watches, &mut path, node, &explorer.host.state);
            enabled = next;
            full = (resident() + explorer.host.resident()) / model::MEGABYTE > u64::from(memory);
            if path.len() > PATHS || full {
                break;
            }
        }
        if path.len() > PATHS {
            stop = Some(format!("The search stops after {PATHS} steps on one path."));
            break;
        }
        if full {
            stop = Some(model::limit_text(&format!("memory limit of {memory} MB"), ""));
            break;
        }
        paths += 1;
        if path.iter().any(|node| node.quiet && node.waits && !node.cut) {
            waits = Some(options.max_messages);
        }
        if path.last().is_some_and(|node| node.cut) {
            cut = options.max_operations;
            if endless && repeats.is_none() {
                let operations = explorer.host.state.operations.values();
                let operations: Vec<(&str, &str)> = operations.map(|operation| (operation.kind.as_str(), operation.name.as_str())).collect();
                let positions = Model::convert(project, class, options).map(|model| model.positions).unwrap_or_default();
                repeats = model::repeated(&operations, &positions);
            }
        }
        let operations = &explorer.host.state.operations;
        seen.extend(
            operations
                .values()
                .filter(|operation| matches!(operation.kind.as_str(), "activity" | "localActivity" | "child" | "nexus"))
                .map(|operation| operation.name.clone()),
        );
        signals.extend(operations.values().filter(|operation| operation.kind == SENT_SIGNAL).map(|operation| operation.name.clone()));
        for (id, operation) in operations {
            if let Some(values) = explorer.default_results(*id, operation) {
                defaults.entry(operation.name.clone()).or_insert_with(|| values.clone());
            }
        }
        for (watch, progress) in watches.into_iter().zip(&mut progress) {
            progress.witnessed |= watch.progress.witnessed;
            if watch.progress.is_better_than(progress) {
                *progress = Progress { witnessed: progress.witnessed, ..watch.progress };
            }
        }
    }

    let mut results = options.results.clone();
    for (name, values) in defaults {
        results.entry(name).or_insert(values);
    }
    let named = compiled.named.take();
    let supplied = options.results.keys().chain(options.failures.keys());
    let sent = |name: &String| signals.contains(name) && !seen.contains(name);
    let complete = stop.is_none() && cut.is_none();
    if named.iter().any(|(_, name)| sent(name)) || complete && supplied.clone().chain(named.iter().map(|(_, name)| name)).any(|name| !seen.contains(name)) {
        let mut plain = ModelOptions { rules: IndexMap::new(), ..world.clone() };
        plain.results.retain(|name, _| seen.contains(name));
        plain.failures.retain(|name, _| seen.contains(name));
        let model = Model::convert(project, class, &plain).ok();
        let externals = model.as_ref().map(|model| model.externals.clone()).unwrap_or_default();
        let model = model.map(|model| model.operations());
        let mut known = seen.clone();
        known.extend(model.iter().flat_map(|model| model.keys().cloned()));
        let is_external = |name: &String| (signals.contains(name) || externals.contains(name)) && !options.results.contains_key(name);
        let absent = |name: &&String| {
            !is_external(name) && (sent(name) || model.as_ref().is_some_and(|model| !seen.contains(*name) && options.operation(model, name).is_none()))
        };
        if let Some(name) = supplied.clone().find(absent) {
            let source = if options.results.contains_key(name) { "the option results" } else { "the option failures" };
            let names = model.as_ref().map_or_else(|| known.iter().map(String::as_str).collect(), |model| model.keys().map(String::as_str).collect());
            return Err(Error::missing(source, "activity or child workflow", name, names));
        }
        if let Some((rule, name)) = named
            .into_iter()
            .find(|(_, name)| sent(name) || complete && !known.contains(name) && !options.results.contains_key(name) && !options.failures.contains_key(name))
        {
            return Err(Error::missing(&format!("the rule {rule}"), "activity or child workflow", &name, known.iter().map(String::as_str).collect()));
        }
    }
    let mut outcomes: Vec<Outcome> =
        checks[..first].iter().zip(&progress).map(|(check, progress)| outcome(check, progress, cut, stop.as_deref(), repeats.as_deref(), waits)).collect();
    if standard {
        let listed: Vec<String> = model::Model::convert(project, class, options).map(|model| model.operations().into_keys().collect()).unwrap_or_default();
        let operations: IndexSet<&str> = seen.iter().chain(options.results.keys().chain(options.failures.keys())).chain(&listed).map(String::as_str).collect();
        for check in standard_checks(operations.into_iter().collect())? {
            let evaluated = checks[first..].iter().zip(&progress[first..]).find(|(other, _)| other.name == check.name);
            let started = Progress {
                witnessed: matches!(&check.test, Test::Exists { test: Expression::Started(call), .. } if seen.contains(&call.name)),
                ..Progress::default()
            };
            let (check, progress) = evaluated.unwrap_or((&check, &started));
            outcomes.push(outcome(check, progress, cut, stop.as_deref(), repeats.as_deref(), waits));
        }
    }
    if model::has_start_values(options, &arguments) {
        for step in outcomes.iter_mut().flat_map(|outcome| &mut outcome.trace) {
            model::write_start_values(&mut step.events, &arguments);
            step.events = sorted(step.events.take());
        }
    }

    Ok(Exploration { paths, outcomes, results })
}

fn php_arguments(project: &Project, class: &str, options: &ModelOptions) -> Result<Arguments> {
    let arguments = model::workflow_arguments(project, class, &ModelOptions { alternatives: None, ..options.clone() })?;
    let Arguments::List(mut values) = arguments else {
        return Ok(arguments);
    };
    if values == options.arguments.tuples()[0].1 {
        return Ok(Arguments::List(values));
    }
    let handler = project.workflow(class)?.handler;
    let parameters = project.method(class, &handler)?.map(|method| method.parameters.clone()).unwrap_or_default();
    for (value, parameter) in values.iter_mut().zip(parameters) {
        match parameter.default.as_ref().map(|default| &default.node) {
            Some(Node::ClassConstant { class: owner, name }) if is_case(project, owner, name)? => *value = json!({ "name": name }),
            Some(_) if is_float(parameter.hint.as_ref()) => *value = value.as_f64().map_or(value.take(), Value::from),
            _ => {}
        }
    }

    Ok(Arguments::List(values))
}

fn is_case(project: &Project, class: &str, name: &str) -> Result<bool> {
    Ok(project.find(class)?.is_some_and(|class| class.kind == ClassKind::Enum && class.constants.iter().any(|case| case.is_case && case.name == name)))
}

fn is_float(hint: Option<&Hint>) -> bool {
    match hint {
        Some(Hint::Nullable(inner)) => is_float(Some(inner)),
        Some(Hint::Name(kind)) => kind == "float",
        _ => false,
    }
}

fn names<'a>(
    class: &'a str,
    operations: Option<Vec<&'a str>>,
    types: &'a Types<'a>,
    fields: &'a [String],
    messages: &'a [String],
    updates: &'a [String],
    queries: &'a [String],
) -> Names<'a> {
    Names {
        class,
        types: None,
        classes: Some(types),
        operations,
        fields: fields.iter().map(String::as_str).collect(),
        messages: messages.iter().map(String::as_str).collect(),
        updates: updates.iter().map(String::as_str).collect(),
        queries: queries.iter().map(String::as_str).collect(),
        received: Default::default(),
        queried: Default::default(),
        logged: Default::default(),
        named: Default::default(),
        undelivered: String::new(),
        origins: None,
    }
}

fn messages_of(kind: &str, messages: &IndexMap<String, Vec<Vec<Value>>>) -> Vec<Value> {
    let variants = messages.iter().flat_map(|(name, variants)| variants.iter().map(move |arguments| (name, arguments)));

    variants.map(|(name, arguments)| json!({ "event": kind, "message": { name: arguments } })).collect()
}

fn outcome(check: &Check, progress: &Progress, cut: Option<usize>, stop: Option<&str>, repeats: Option<&str>, waits: Option<usize>) -> Outcome {
    let decided = if check.holds { progress.failure.is_some() } else { progress.witnessed };
    let (verdict, message) = if let Some(reason) = stop.filter(|_| !decided) {
        (Verdict::Undetermined, Some(reason.to_string()))
    } else if let Some(bound) = cut.filter(|_| check.holds && !decided) {
        (Verdict::Undetermined, Some(model::looped(rules::unviolated(&check.name, bound, ""), repeats)))
    } else if let Some(messages) = waits.filter(|_| !decided && matches!((&check.failure, &check.test), (Failure::CanFinish, _) | (_, Test::Finishes))) {
        (Verdict::Undetermined, Some(rules::unfinished(&check.failure, messages)))
    } else if check.holds != decided {
        (Verdict::Holds, None)
    } else if !check.holds && cut.is_some() {
        (Verdict::Undetermined, Some(model::looped(check.failure.message(&check.rule, cut), repeats)))
    } else if check.name == finishes_after_cancel::NAME && progress.is_lost_by_the_sdk && stop.is_none() {
        (check.verdict, Some(format!("{} {}", check.failure.message(&check.rule, None), finishes_after_cancel::LOST_BY_THE_SDK)))
    } else {
        (check.verdict, Some(check.failure.message(&check.rule, None)))
    };
    let passed = verdict == Verdict::Holds;
    let (trace, r#loop, values) = match &progress.failure {
        Some((_, r#loop, trace)) if !passed => (trace.iter().map(copy).collect(), *r#loop, progress.values.clone()),
        _ => (vec![], None, vec![]),
    };
    let unreached = check.test.unreached().filter(|_| !passed && (decided || (stop.is_none() && !check.holds)));

    Outcome {
        rule: check.rule.clone(),
        check: check.name.clone(),
        passed,
        verdict,
        message,
        values,
        unreached,
        trace,
        r#loop,
        assumptions: vec![],
        library_calls: vec![],
        open: None,
    }
}

fn copy(step: &Step) -> Step {
    Step { status: step.status.clone(), events: step.events.clone(), commands: step.commands.clone() }
}

fn visit(checks: &[Check], watches: &mut [Watch], path: &mut Vec<Task>, node: Task, state: &State) {
    path.push(node);
    for (check, watch) in checks.iter().zip(watches) {
        if watch.progress.failure.is_none()
            && let Some((index, r#loop)) = observe(&check.test, path, state, watch)
        {
            watch.progress.failure = Some((index, r#loop, path[1..=index].iter().map(step).collect()));
            watch.progress.values = values(&check.test, state, None);
            watch.progress.is_lost_by_the_sdk = state.loses_completion();
        }
    }
}

fn observe(test: &Test, path: &[Task], state: &State, watch: &mut Watch) -> Option<(usize, Option<usize>)> {
    let index = path.len() - 1;
    let node = &path[index];
    let holds = |test: &Expression| truth(test, state);
    let legal_end = !node.owes && !node.cut;
    match test {
        Test::Always(test) => (!holds(test)).then_some((index, None)),
        Test::Exists { test, uncut } => {
            watch.progress.witnessed |= holds(test) && !(*uncut && node.cut);
            None
        }
        Test::Eventually(test) => {
            watch.reached |= holds(test);
            (!watch.reached && legal_end).then_some((index, index.checked_sub(1)))
        }
        Test::Finishes => (node.quiet && !node.cut && !node.waits && !FINISHED.contains(&state.status.as_str())).then_some((index, index.checked_sub(1))),
        Test::LeadsTo(from, to) => {
            if holds(to) {
                watch.pending = false;
            } else if holds(from) {
                watch.pending = true;
            }
            (watch.pending && legal_end).then_some((index, index.checked_sub(1)))
        }
        Test::Step(from, to) => {
            let failed = index > 0 && !node.lost && watch.before && !holds(to);
            watch.before = holds(from);
            failed.then_some((index, None))
        }
    }
}

fn step(node: &Task) -> Step {
    Step { status: json!(node.status), events: sorted(Value::Array(node.batch.clone())), commands: sorted(Value::Array(node.commands.clone())) }
}

impl Explorer<'_> {
    fn step(&mut self, batch: Vec<Value>) -> Result<(Task, Vec<Vec<Value>>)> {
        let lost = batch.first().is_some_and(|event| event["event"] == "lost");
        let commands = match lost {
            true => {
                self.host.lose(batch[0]["id"].as_u64().unwrap_or_default());
                vec![]
            }
            false => self.host.deliver(&batch)?.into_iter().flat_map(|frame| frame.as_array().cloned().unwrap_or_default()).collect(),
        };
        let (mut node, enabled) = self.node(batch, commands)?;
        node.lost = lost;

        Ok((node, enabled))
    }

    fn node(&self, batch: Vec<Value>, commands: Vec<Value>) -> Result<(Task, Vec<Vec<Value>>)> {
        let state = &self.host.state;
        let cut = self.options.max_operations.is_some_and(|maximum| {
            !state.is_closed()
                && state.operations.values().filter(|operation| !matches!(operation.kind.as_str(), "childStart" | "nexusStart")).count() > maximum
        });
        let mut enabled: Vec<Vec<Value>> = vec![];
        let mut owes = false;
        if !state.is_closed() && !cut {
            let replies = self.replies(state)?;
            owes = state.status == "new" || !replies.is_empty() || !state.due.is_empty();
            let (mut frontier, size) = match state.status.as_str() {
                "new" => (self.starts(), self.options.batch_size.saturating_sub(1)),
                _ => (vec![vec![]], self.options.batch_size),
            };
            enabled.extend(frontier.iter().filter(|events| !events.is_empty()).cloned());
            for _ in 0..size {
                if frontier.is_empty() {
                    break;
                }
                frontier = frontier
                    .iter()
                    .flat_map(|events| {
                        self.candidates(state, events, &replies).into_iter().map(move |event| [events.clone(), occurred(state, events, event)].concat())
                    })
                    .collect();
                enabled.extend(frontier.iter().cloned());
            }
            enabled = unique(enabled);
            if !state.due.is_empty() {
                enabled.push(vec![]);
                enabled = enabled.into_iter().map(|events| placed(state, events)).collect();
            }
            if state.lost < self.options.lost_attempts {
                let losable = state.operations.iter().filter(|(id, operation)| {
                    matches!(operation.kind.as_str(), "activity" | "localActivity") && operation.status == "open" && has_attempt(operation, &state.launches[id])
                });
                enabled.extend(losable.map(|(id, _)| vec![json!({ "event": "lost", "id": id })]));
            }
        }

        let served = |event: &Value| matches!(event["event"].as_str(), Some("start" | "reply" | "signal" | "update"));
        let quiet = !enabled.iter().flatten().any(served);
        let messages = !self.signals.is_empty() || !self.updates.is_empty();
        let waits = state.status == "running" && state.messages == self.options.max_messages && messages;

        Ok((Task { status: state.status.clone(), batch, commands, lost: false, owes, cut, quiet, waits }, enabled))
    }

    fn starts(&self) -> Vec<Vec<Value>> {
        let tuples = self.options.arguments.tuples();
        tuples
            .into_iter()
            .map(|(tuple, _)| match tuple {
                Some(name) => vec![json!({ "event": "start", "arguments": name })],
                None => vec![json!({ "event": "start" })],
            })
            .collect()
    }

    fn candidates(&self, state: &State, events: &[Value], replies: &[Value]) -> Vec<Value> {
        let is_local = |event: &Value| {
            event["event"] == "reply"
                && event["id"].as_u64().and_then(|id| state.operations.get(&id)).is_some_and(|operation| operation.kind == "localActivity")
        };
        if events.iter().any(is_local) {
            return vec![];
        }
        let has = |kind: &str| events.iter().any(|event| event["event"] == kind);
        let number = state.messages + events.iter().filter(|event| event["event"] == "signal" || event["event"] == "update").count() + 1;
        let early = !has("reply") && !has("update");
        let allowed = number <= self.options.max_messages;
        let mut result: Vec<Value> = vec![];
        if early && allowed {
            result.extend(self.signals.iter().cloned());
        }
        if early && self.options.cancellable && !state.cancel_requested && !has("cancel") {
            result.push(json!({ "event": "cancel" }));
        }
        if !has("update") {
            let is_possible = |id: u64| !is_answered(events, id) && !state.is_too_early(events, id);
            result.extend(replies.iter().filter(|reply| reply["id"].as_u64().is_some_and(is_possible) && (events.is_empty() || !is_local(reply))).cloned());
        }
        if allowed {
            result.extend(self.updates.iter().filter(|update| keeps_names_together(events, update)).map(|update| {
                let mut update = update.clone();
                update["update"] = json!(format!("update-{number}"));
                update
            }));
        }
        let mut unique = vec![];
        for event in result {
            if !unique.iter().any(|other| equal(other, &event)) {
                unique.push(event);
            }
        }

        unique
    }

    fn replies(&self, state: &State) -> Result<Vec<Value>> {
        let mut result = vec![];
        for (id, operation) in state.operations.iter().filter(|(_, operation)| operation.status == "open") {
            let accepted = json!({ "event": "reply", "id": id, "ok": true, "value": null });
            let refused = |name: &str| {
                let failures = self.options.failures.get(name).map_or(&[][..], Vec::as_slice);
                failures.iter().map(|given| json!({ "event": "reply", "id": id, "ok": false, "error": given.error() }))
            };
            match operation.kind.as_str() {
                "activity" if !has_attempt(operation, &state.launches[id]) => {
                    let error = throwable("ActivityFailure", "", throwable("TimeoutFailure", "activity StartToClose timeout", Value::Null));
                    result.push(json!({ "event": "reply", "id": id, "ok": false, "error": error }));
                }
                "activity" => result.extend(self.outcomes(*id, operation, "ActivityFailure")?),
                "localActivity" => result.extend(self.outcomes(*id, operation, "")?),
                "child" => result.extend(self.outcomes(*id, operation, "ChildWorkflowFailure")?),
                "childStart" => {
                    result.push(accepted);
                    if self.options.failures.get(&state.operations[&(id - 1)].name).is_some_and(|failures| failures.iter().any(Given::is_a_failed_start)) {
                        let error = throwable("ChildWorkflowFailure", "", throwable(APPLICATION_FAILURE, CHILD_EXISTS, Value::Null));
                        result.push(json!({ "event": "reply", "id": id, "ok": false, "error": error }));
                    }
                }
                "childSignal" => {
                    result.push(accepted);
                    result.extend(refused(&operation.name));
                }
                "externalCancel" => {
                    result.push(accepted);
                    result.extend(refused(CANCEL_EXTERNAL));
                }
                "nexus" if !state.due.contains(id) => {
                    result.extend(self.outcomes(*id, operation, "NexusOperationFailure")?);
                    if operation.cancelled && state.launches[id].cancellation == "WaitRequested" {
                        result.push(canceled(*id));
                    }
                }
                "nexusStart" if !state.due.contains(&(id - 1)) => {
                    result.push(json!({ "event": "reply", "id": id, "ok": true, "value": { "async": true, "token": format!("token-{}", id - 1) } }));
                }
                "nexus" | "nexusStart" => {}
                _ => result.push(json!({ "event": "reply", "id": id, "ok": true, "value": [] })),
            }
        }

        Ok(result)
    }

    fn model(&self) -> Option<&Model> {
        let options = || ModelOptions { rules: IndexMap::new(), ..self.options.clone() };

        self.model.get_or_init(|| Model::convert(self.project, self.class, &options()).ok()).as_ref()
    }

    fn default_results(&self, id: u64, operation: &Operation) -> Option<&Vec<Value>> {
        if operation.kind == "child" {
            return self.model()?.results.get(&operation.name);
        }

        self.host.defaults.get(&id)?.as_ref()
    }

    fn outcomes(&self, id: u64, operation: &Operation, wrapper: &str) -> Result<Vec<Value>> {
        let name = &operation.name;
        let failures = self.options.failures.get(name).map_or(&[][..], Vec::as_slice);
        let results = match self.options.results.get(name).or_else(|| self.default_results(id, operation)) {
            Some(results) => results.clone(),
            _ if let Some(object) =
                self.host.types.get(&id).cloned().flatten().map(|class| model::object_default(self.project, &class)).transpose()?.flatten() =>
            {
                vec![object]
            }
            _ => {
                let shape = format!("\"results\": {{\"{name}\": [<result>]}}");
                let action = Action::Give(&shape).text();
                if matches!(operation.kind.as_str(), "activity" | "localActivity") {
                    return Err(Error::Project(format!("The activity {name} needs a result in the options. {action}")));
                }
                return Err(Error::Project(format!("Set the results of {name}. {action}")));
            }
        };
        if results.is_empty() && failures.is_empty() {
            let shape = format!("\"results\": {{\"{name}\": [<result>]}} or \"failures\": {{\"{name}\": [\"<message>\"]}}");
            return Err(Error::Project(format!("The operation {name} has no result and no failure. {}", Action::Give(&shape).text())));
        }
        let failures = failures.iter().filter(|given| operation.kind != "child" || !given.is_a_failed_start());
        let mut errors: Vec<Value> = failures.map(Given::error).collect();
        if operation.cancelled {
            errors.push(throwable("CanceledFailure", "", Value::Null));
        }
        let mut replies: Vec<Value> = results.into_iter().map(|value| json!({ "event": "reply", "id": id, "ok": true, "value": value })).collect();
        let message = if operation.kind == "nexus" { "nexus operation completed unsuccessfully" } else { "" };
        let wrapped = |error: Value| if wrapper.is_empty() { error } else { throwable(wrapper, message, error) };
        replies.extend(errors.into_iter().map(|error| json!({ "event": "reply", "id": id, "ok": false, "error": wrapped(error) })));

        Ok(replies)
    }
}

fn keeps_names_together(events: &[Value], update: &Value) -> bool {
    let name = |event: &Value| event["message"].as_object().and_then(|message| message.keys().next().cloned());
    let is_same = |event: &Value| event["event"] == "update" && name(event) == name(update);

    !events.iter().any(is_same) || events.last().is_some_and(is_same)
}

fn has_attempt(operation: &Operation, launch: &Launch) -> bool {
    launch.attempts == 0 || (operation.executed as u64) < launch.attempts
}

fn throwable(class: &str, message: &str, previous: Value) -> Value {
    json!({ "class": class, "message": message, "previous": previous })
}

fn unique(batches: Vec<Vec<Value>>) -> Vec<Vec<Value>> {
    let mut result: Vec<Vec<Value>> = vec![];
    for batch in batches {
        if !result.iter().any(|other| other.len() == batch.len() && other.iter().zip(&batch).all(|(left, right)| equal(left, right))) {
            result.push(batch);
        }
    }

    result
}

fn occurred(state: &State, events: &[Value], event: Value) -> Vec<Value> {
    if event["event"] == "reply" { both(state, events, event) } else { vec![event] }
}

fn placed(state: &State, events: Vec<Value>) -> Vec<Value> {
    let early = events.iter().take_while(|event| event["event"] == "signal" || event["event"] == "cancel").count();
    let due = state.due.iter().flat_map(|id| both(state, &[], canceled(*id)));

    events[..early].iter().cloned().chain(due).chain(events[early..].iter().cloned()).collect()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Source {
    Model,
    Run,
}

pub fn replay(project: &Project, class: &str, options: &ModelOptions, trace: &[Value], source: Source) -> Result<(String, bool)> {
    let shown = ModelOptions { arguments: php_arguments(project, class, options)?, ..options.clone() };
    let mut host = Host::start_with_flags(&project.directory, class, shown.arguments.clone(), &options.flags)?;
    let mut lines = vec![format!("{class}   replay")];
    let mut operations = HashMap::new();
    for (index, step) in trace.iter().enumerate() {
        let events: Vec<Value> = step["events"].as_array().into_iter().flatten().cloned().collect();
        let commands = match events.first().filter(|event| event["event"] == "lost") {
            Some(lost) => {
                host.lose(lost["id"].as_u64().unwrap_or_default());
                vec![]
            }
            None => {
                let effects: VecDeque<Value> = step["commands"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|command| command["command"] == "SideEffect")
                    .map(|command| command["value"].clone())
                    .collect();
                host.replay = Some(effects).filter(|effects| source == Source::Run && !effects.is_empty());
                host.deliver(&events)?.into_iter().flat_map(|frame| frame.as_array().cloned().unwrap_or_default()).collect()
            }
        };
        let actual = sorted(Value::Array(commands));
        let expected: Value = step["commands"].as_array().into_iter().flatten().map(|command| trace_command(command, source)).collect();
        let replayed = Step { status: json!(host.state.status), events: Value::Array(events), commands: actual.clone() };
        lines.extend(report::step_lines(&shown, &mut operations, index + 1, &replayed));
        lines.push(format!("         state: {}", host.state.workflow));
        if masked(actual.clone(), &expected) != expected {
            lines.push(format!("The real worker sends other commands in the workflow task {}.", index + 1));
            lines.push(format!("  the trace: {expected}"));
            lines.push(format!("  the real worker: {actual}"));
            return Ok((escaped_text(&lines), false));
        }
    }
    lines.push(format!("status: {}", host.state.status));

    Ok((escaped_text(&lines), true))
}

fn escaped_text(lines: &[String]) -> String {
    lines.iter().map(|line| report::escaped(line)).collect::<Vec<_>>().join("\n")
}

fn trace_command(command: &Value, source: Source) -> Value {
    let mut result = command.clone();
    if let Some(fields) = result.as_object_mut() {
        fields.shift_remove("at");
    }
    let Some(fields) = result.as_object_mut().filter(|_| source == Source::Model) else {
        return result;
    };
    if fields["command"] == "SignalExternalWorkflow"
        && let Some(child) = fields.shift_remove("child")
    {
        fields.insert("workflow".into(), json!(format!("child-{child}")));
    }

    sorted(result)
}

fn masked(actual: Value, expected: &Value) -> Value {
    if *expected == json!({ "constant": "Opaque" }) {
        return expected.clone();
    }
    match (actual, expected) {
        (Value::Array(items), Value::Array(others)) => {
            items.into_iter().enumerate().map(|(index, item)| masked(item, others.get(index).unwrap_or(&Value::Null))).collect()
        }
        (Value::Object(fields), Value::Object(others)) => Value::Object(
            fields
                .into_iter()
                .map(|(name, item)| {
                    let other = others.get(&name).unwrap_or(&Value::Null);
                    (name, masked(item, other))
                })
                .collect(),
        ),
        (other, _) => other,
    }
}

#[cfg(target_os = "macos")]
fn resident() -> u64 {
    let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
    let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_taskinfo>()).unwrap_or(libc::c_int::MAX);
    match unsafe { libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDTASKINFO, 0, (&raw mut info).cast(), size) } == size {
        true => info.pti_resident_size,
        false => 0,
    }
}

#[cfg(not(target_os = "macos"))]
fn resident() -> u64 {
    let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|text| text.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or_default();
    pages * u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or_default()
}
