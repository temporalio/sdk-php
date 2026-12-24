use crate::cache;
use crate::compiler::CANCEL_EXTERNAL;
use crate::error::{Action, Error, Result};
use crate::host::{Host, Operation, State, both, canceled, is_answered};
use crate::model::{self, Cases, Model, Outcome, Step, sorted};
use crate::options::{Arguments, Engine, ModelOptions, Standard};
use crate::project::Project;
use crate::report;
use crate::rules::{self, Call, Check, Expression, Failure, Names, Returned, Test, Verdict, is_any};
use crate::tla;
use crate::types::Types;
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use std::cell::OnceCell;
use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};
use std::path::Path;

pub const PATHS: usize = 20000;
const SENT_SIGNAL: &str = "childSignal";
const CHILD_EXISTS: &str = "child workflow execution already started";
const FINISHED: [&str; 4] = ["completed", "failed", "cancelled", "continued"];

pub struct Exploration {
    pub paths: usize,
    pub outcomes: Vec<Outcome>,
    pub results: IndexMap<String, Vec<Value>>,
}

struct Node {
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
    witnessed: bool,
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

const NO_CHECK: &str = "The options give no check. Give a rule, or remove the option \"standard\": false.";

pub fn check(project: &Project, class: &str, options: &ModelOptions, directory: &Path) -> Result<Vec<Outcome>> {
    let gives_no_rule = options.rules.is_empty() && options.invariants.is_empty() && options.properties.is_empty();
    let options = &match options.standard {
        Standard::Switch(false) if gives_no_rule && options.standard_omitted => ModelOptions { standard: Standard::Switch(true), ..options.clone() },
        Standard::Switch(false) if gives_no_rule => return Err(Error::Project(NO_CHECK.into())),
        _ => options.clone(),
    };
    let cached = ModelOptions { cache: Some(directory.join(cache::DIRECTORY)), ..options.clone() };
    match options.engine {
        Engine::Run => run(project, class, options, PATHS),
        Engine::Model => Cases::convert(project, class, &cached)?.check(directory),
    }
}

pub fn run(project: &Project, class: &str, options: &ModelOptions, limit: usize) -> Result<Vec<Outcome>> {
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
        model::undetermined_without_failures(&mut outcomes);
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
    for module in [include_str!("specification.tla"), include_str!("../runtime/PhpValues.tla")] {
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
    let arguments = model::workflow_arguments(project, class, options, Engine::Run)?;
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
        let checks = rules::standard(&names_with(Some(operations)), bounded, options.cancellable);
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
            full = (model::resident() + explorer.host.resident()) / model::MEGABYTE > u64::from(memory);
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
            if let Some(failure) = watch.progress.failure.filter(|(index, ..)| progress.failure.as_ref().is_none_or(|(other, ..)| index < other)) {
                progress.failure = Some(failure);
                progress.values = watch.progress.values;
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
        (Verdict::Undetermined, Some(model::looped(rules::unviolated(&check.name, bound), repeats)))
    } else if let Some(messages) = waits.filter(|_| !decided && matches!((&check.failure, &check.test), (Failure::CanFinish, _) | (_, Test::Finishes))) {
        (Verdict::Undetermined, Some(rules::unfinished(&check.failure, messages)))
    } else if check.holds != decided {
        (Verdict::Holds, None)
    } else if !check.holds && cut.is_some() {
        (Verdict::Undetermined, Some(model::looped(check.failure.message(&check.rule, cut), repeats)))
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
        engine: Engine::Run,
        assumptions: vec![],
    }
}

fn copy(step: &Step) -> Step {
    Step { status: step.status.clone(), events: step.events.clone(), commands: step.commands.clone() }
}

fn visit(checks: &[Check], watches: &mut [Watch], path: &mut Vec<Node>, node: Node, state: &State) {
    path.push(node);
    for (check, watch) in checks.iter().zip(watches) {
        if watch.progress.failure.is_none()
            && let Some((index, r#loop)) = observe(&check.test, path, state, watch)
        {
            watch.progress.failure = Some((index, r#loop, path[1..=index].iter().map(step).collect()));
            watch.progress.values = values(&check.test, state, None);
        }
    }
}

fn observe(test: &Test, path: &[Node], state: &State, watch: &mut Watch) -> Option<(usize, Option<usize>)> {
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

fn step(node: &Node) -> Step {
    Step { status: json!(node.status), events: sorted(Value::Array(node.batch.clone())), commands: sorted(Value::Array(node.commands.clone())) }
}

fn truth(test: &Expression, state: &State) -> bool {
    value(test, state).as_bool().unwrap_or(false)
}

pub(crate) fn values(test: &Test, state: &State, received: Option<&Value>) -> Vec<String> {
    let mut lines = vec![];
    for atom in test.atoms() {
        let shown = match atom {
            Expression::Status(_) => json!(state.status),
            Expression::PhpError if !state.php_error.is_null() => state.php_error.clone(),
            Expression::Received(call) if let Some(received) = received => received[rules::label(call)]["count"].clone(),
            _ => value(atom, state),
        };
        let text = match shown {
            _ if missing(atom, state) || opaque(&shown) => "unknown".into(),
            Value::String(text) if matches!(atom, Expression::Status(_) | Expression::PhpError) => text,
            other => other.to_string(),
        };
        lines.push(format!("{} = {text}", rules::describe(atom)));
    }

    lines
}

fn opaque(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.get("constant").is_some_and(|constant| constant == "Opaque") || fields.values().any(opaque),
        Value::Array(items) => items.iter().any(opaque),
        _ => false,
    }
}

fn compare_numbers(left: &Value, right: &Value) -> Option<Ordering> {
    match (left.as_number()?.as_i128(), right.as_number()?.as_i128()) {
        (Some(a), Some(b)) => Some(a.cmp(&b)),
        _ => left.as_f64()?.partial_cmp(&right.as_f64()?),
    }
}

fn equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(_), Value::Number(_)) => compare_numbers(left, right) == Some(Ordering::Equal),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(x, y)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().zip(b).all(|((k, x), (l, y))| k == l && equal(x, y)),
        _ => left == right,
    }
}

fn value(test: &Expression, state: &State) -> Value {
    if let Expression::Equals(left, right) | Expression::Less(left, right) | Expression::Greater(left, right) = test
        && [left, right].into_iter().any(|side| missing(side, state))
    {
        return Value::Bool(false);
    }
    let any = |call: &Call, test: fn(&Operation) -> bool| Value::Bool(named(state, call).any(test));
    let updates = |call: &Call, statuses: &[&str], result: Option<&Value>| {
        let counted = state.updates.values().filter(|update| {
            update.name == call.name
                && fits(&update.args, call.arguments.as_ref())
                && statuses.contains(&update.status.as_str())
                && result.is_none_or(|result| fits(&json!([update.result]), Some(&vec![result.clone()])))
        });
        json!(counted.count())
    };
    match test {
        Expression::Status(status) => Value::Bool(state.status == *status),
        Expression::Finished => Value::Bool(FINISHED.contains(&state.status.as_str())),
        Expression::Started(call) => any(call, |_| true),
        Expression::Completed(call) => any(call, |operation| operation.status == "completed"),
        Expression::Failed(call) => any(call, |operation| operation.status == "failed"),
        Expression::Cancelled(call) => any(call, |operation| operation.cancelled),
        Expression::Open(call) => any(call, |operation| operation.status == "open"),
        Expression::Executed(call) => json!(named(state, call).map(|operation| operation.executed).sum::<usize>()),
        Expression::Calls(call) => json!(named(state, call).count()),
        Expression::SentSignals(sent) => {
            let signal = sent.signal();
            let targets = |operation: &Operation| {
                signal.child.as_ref().is_none_or(|child| operation.target["child"] == *child)
                    && signal.workflow.as_ref().is_none_or(|workflow| operation.target["workflow"] == *workflow)
            };
            let sent = state.operations.values().filter(|operation| {
                operation.kind == SENT_SIGNAL && operation.name == signal.name && fits(&operation.args, signal.arguments.as_ref()) && targets(operation)
            });
            json!(sent.count())
        }
        Expression::CalledWith { name, arguments } => any(&Call { name: name.clone(), arguments: Some(arguments.clone()) }, |_| true),
        Expression::Received(call) => {
            json!(state.received.iter().filter(|(name, args)| *name == call.name && fits(args, call.arguments.as_ref())).count())
        }
        Expression::AcceptedUpdates(call) => updates(call, &["accepted", "completed", "failed"], None),
        Expression::RejectedUpdates(call) => updates(call, &["rejected"], None),
        Expression::CompletedUpdates(call) => updates(call, &["completed"], None),
        Expression::FailedUpdates(call) => updates(call, &["failed"], None),
        Expression::UpdateResults(Returned { name, arguments, result }) => {
            updates(&Call { name: name.clone(), arguments: arguments.clone() }, &["completed"], Some(result))
        }
        Expression::Result(path) => part(&state.result, path).unwrap_or_default(),
        Expression::Property(path) => part(&state.workflow, path).unwrap_or_default(),
        Expression::Continuation(path) => part(&state.result, path).unwrap_or_default(),
        Expression::Query(call) => state.queries.get(&rules::label(call)).cloned().unwrap_or_default(),
        Expression::Value(value) => value.clone(),
        Expression::Equals(left, right) => Value::Bool(equal(&value(left, state), &value(right, state))),
        Expression::Less(left, right) => Value::Bool(compare_numbers(&value(left, state), &value(right, state)) == Some(Ordering::Less)),
        Expression::Greater(left, right) => Value::Bool(compare_numbers(&value(left, state), &value(right, state)) == Some(Ordering::Greater)),
        Expression::Not(test) => Value::Bool(!truth(test, state)),
        Expression::And(items) => Value::Bool(items.iter().all(|item| truth(item, state))),
        Expression::Or(items) => Value::Bool(items.iter().any(|item| truth(item, state))),
        Expression::Implies(left, right) => Value::Bool(!truth(left, state) || truth(right, state)),
        Expression::OneOf(items) => value(&rules::one_of(items), state),
        Expression::OpenOperation => Value::Bool(state.operations.values().any(|operation| operation.status == "open")),
        Expression::HandlerRunning => Value::Bool(!state.handlers),
        Expression::PhpError => Value::Bool(!state.php_error.is_null()),
        Expression::CancelRequested => Value::Bool(state.cancel_requested),
    }
}

fn fits(values: &Value, arguments: Option<&Vec<Value>>) -> bool {
    let fit = |pattern: &Vec<Value>, values: &Vec<Value>| {
        values.len() == pattern.len() && values.iter().zip(pattern).all(|(value, item)| is_any(item) || equal(value, item))
    };

    arguments.is_none_or(|pattern| values.as_array().is_some_and(|values| fit(pattern, values)))
}

fn named<'a>(state: &'a State, call: &'a Call) -> impl Iterator<Item = &'a Operation> {
    state
        .operations
        .values()
        .filter(move |operation| operation.kind != SENT_SIGNAL && operation.name == call.name && fits(&operation.args, call.arguments.as_ref()))
}

fn missing(test: &Expression, state: &State) -> bool {
    match test {
        Expression::Result(path) => state.status != "completed" || part(&state.result, path).is_none(),
        Expression::Property(path) => part(&state.workflow, path).is_none(),
        Expression::Continuation(path) => state.status != "continued" || part(&state.result, path).is_none(),
        Expression::Query(call) => !state.queries.contains_key(&rules::label(call)),
        _ => false,
    }
}

fn part(value: &Value, path: &[String]) -> Option<Value> {
    let mut current = value;
    for key in path {
        current = match current {
            Value::Object(fields) => fields.get(key)?,
            Value::Array(items) => {
                let index = key.parse::<usize>().ok()?;
                if index.to_string() != *key {
                    return None;
                }
                items.get(index)?
            }
            _ => return None,
        };
    }

    Some(current.clone())
}

impl Explorer<'_> {
    fn step(&mut self, batch: Vec<Value>) -> Result<(Node, Vec<Vec<Value>>)> {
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

    fn node(&self, batch: Vec<Value>, commands: Vec<Value>) -> Result<(Node, Vec<Vec<Value>>)> {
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
                let losable = state.operations.iter().filter(|(_, operation)| {
                    matches!(operation.kind.as_str(), "activity" | "localActivity") && operation.status == "open" && has_attempt(operation)
                });
                enabled.extend(losable.map(|(id, _)| vec![json!({ "event": "lost", "id": id })]));
            }
        }

        let served = |event: &Value| matches!(event["event"].as_str(), Some("start" | "reply" | "signal" | "update"));
        let quiet = !enabled.iter().flatten().any(served);
        let messages = !self.signals.is_empty() || !self.updates.is_empty();
        let waits = state.status == "running" && state.messages == self.options.max_messages && messages;

        Ok((Node { status: state.status.clone(), batch, commands, lost: false, owes, cut, quiet, waits }, enabled))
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
                let messages = self.options.failures.get(name).map_or(&[][..], Vec::as_slice);
                messages
                    .iter()
                    .map(|message| json!({ "event": "reply", "id": id, "ok": false, "error": throwable("ApplicationFailure", message, Value::Null) }))
            };
            match operation.kind.as_str() {
                "activity" if !has_attempt(operation) => {
                    let error = throwable("ActivityFailure", "", throwable("TimeoutFailure", "activity StartToClose timeout", Value::Null));
                    result.push(json!({ "event": "reply", "id": id, "ok": false, "error": error }));
                }
                "activity" => result.extend(self.outcomes(*id, operation, "ActivityFailure")?),
                "localActivity" => result.extend(self.outcomes(*id, operation, "")?),
                "child" => result.extend(self.outcomes(*id, operation, "ChildWorkflowFailure")?),
                "childStart" => {
                    result.push(accepted);
                    if self
                        .options
                        .failures
                        .get(&state.operations[&(id - 1)].name)
                        .is_some_and(|messages| messages.iter().any(|message| message == CHILD_EXISTS))
                    {
                        let error = throwable("ChildWorkflowFailure", "", throwable("ApplicationFailure", CHILD_EXISTS, Value::Null));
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
                    if operation.cancelled && operation.cancellation == "WaitRequested" {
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
                if operation.kind == "child" && self.model().is_some_and(|model| model.untyped.contains(name)) {
                    return Err(Error::Project(model::untyped_child(name)));
                }
                return Err(Error::Project(format!("Set the results of {name}. {action}")));
            }
        };
        if results.is_empty() && failures.is_empty() {
            let shape = format!("\"results\": {{\"{name}\": [<result>]}} or \"failures\": {{\"{name}\": [\"<message>\"]}}");
            return Err(Error::Project(format!("The operation {name} has no result and no failure. {}", Action::Give(&shape).text())));
        }
        let failures = failures.iter().filter(|message| operation.kind != "child" || *message != CHILD_EXISTS);
        let mut errors: Vec<Value> = failures.map(|message| throwable("ApplicationFailure", message, Value::Null)).collect();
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

fn has_attempt(operation: &Operation) -> bool {
    operation.attempts == 0 || (operation.executed as u64) < operation.attempts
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

const REPLAY_INPUT: &str = "Give one outcome of `check` whose trace is not empty.";
const NO_TRACE: &str = "No outcome of the file has a trace, because a check that holds and a check that finds no run have no trace. Check a rule that a run breaks, and give its outcome.";

fn selected<'a>(file: &'a Value, check: Option<&str>) -> Result<&'a Value> {
    let outcomes = match (file, check) {
        (Value::Array(outcomes), _) => outcomes.as_slice(),
        (_, Some(_)) => std::slice::from_ref(file),
        _ => return Ok(file),
    };
    if let Some(found) = check.and_then(|name| outcomes.iter().find(|outcome| outcome["check"] == name)) {
        return Ok(found);
    }
    let traced: Vec<&Value> = outcomes.iter().filter(|outcome| outcome["trace"].as_array().is_some_and(|steps| !steps.is_empty())).collect();
    let names = traced.iter().map(|outcome| outcome["check"].as_str().unwrap_or_default()).collect::<Vec<_>>().join(", ");
    let message = match (check, traced.as_slice()) {
        (None, [only]) => return Ok(only),
        (None, []) => NO_TRACE.to_string(),
        (Some(name), []) => format!("The file has no outcome of the check {name}. {NO_TRACE}"),
        (Some(name), _) => format!("The file has no outcome of the check {name}. Give --check <name>. Outcomes with a trace: {names}."),
        (None, _) => format!("The file contains {} outcomes with a trace. Give --check <name>. Outcomes with a trace: {names}.", traced.len()),
    };
    Err(Error::Project(message))
}

pub fn replay(project: &Project, class: &str, options: &ModelOptions, file: &Value, check: Option<&str>) -> Result<(String, bool)> {
    let refused = |problem: &str| Error::Project(format!("{problem} {REPLAY_INPUT}"));
    let file = selected(file, check)?;
    match file {
        Value::Object(outcome) => {
            let text = |key: &str| outcome.get(key).and_then(Value::as_str);
            if outcome.get("class").is_some_and(|owner| owner.as_str().is_none_or(str::is_empty)) {
                return Err(Error::Project(format!(
                    "The key class of the outcome is not a text with a class name. Give the name of the workflow class, for example \"class\": {}.",
                    Value::from(class)
                )));
            }
            if let Some(owner) = text("class").filter(|owner| *owner != class) {
                return Err(Error::Project(format!("The outcome belongs to the class {owner}, not to the class {class}. Give the class {owner}.")));
            }
            if !outcome.contains_key("trace") {
                return Err(refused("The outcome has no trace."));
            }
        }
        _ => return Err(refused("The file does not contain an outcome of `check`.")),
    }
    let outcome: Outcome = serde_path_to_error::deserialize(file).map_err(|error| {
        let path = error.path().to_string();
        let problem = error.into_inner();
        match path.as_str() {
            "." => refused(&format!("The outcome is not valid: {problem}.")),
            _ => refused(&format!("The key {path} of the outcome is not valid: {problem}.")),
        }
    })?;
    if outcome.trace.is_empty() {
        let reason = match (outcome.verdict, &outcome.unreached) {
            (Verdict::Violated, Some(_)) => ", because no run reaches the state that the check looks for".to_string(),
            (Verdict::Violated, None) => String::new(),
            (Verdict::Holds, _) => ", because no run breaks the check".to_string(),
            (other, _) => format!(", because the check has the verdict {}", json!(other).as_str().unwrap_or_default()),
        };
        return Err(Error::Project(format!("The outcome {} has no trace{reason}. Give an outcome that has a trace.", outcome.check)));
    }
    let (steps, engine) = (outcome.trace, outcome.engine);
    let choices = model::choices(&steps);
    if !choices.is_empty() {
        return Err(Error::Project(rules::guessed(&choices)));
    }
    for (index, step) in steps.iter().enumerate() {
        for event in step.events.as_array().into_iter().flatten() {
            if let Some(kind @ ("signal" | "update")) = event["event"].as_str()
                && event["message"].as_object().is_none_or(|message| message.is_empty())
            {
                return Err(Error::Project(format!("The step {} of the trace file has a {kind} event without the field message.", index + 1)));
            }
        }
    }
    let shown = ModelOptions { arguments: model::workflow_arguments(project, class, options, Engine::Run)?, ..options.clone() };
    let mut host = Host::start_with_flags(&project.directory, class, shown.arguments.clone(), &options.flags)?;
    let mut lines = vec![format!("{class}   replay")];
    let mut operations = HashMap::new();
    for (index, step) in steps.iter().enumerate() {
        let events: Vec<Value> = step.events.as_array().into_iter().flatten().cloned().collect();
        let commands = match events.first().filter(|event| event["event"] == "lost") {
            Some(lost) => {
                host.lose(lost["id"].as_u64().unwrap_or_default());
                vec![]
            }
            None => {
                let effects: VecDeque<Value> = step
                    .commands
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|command| command["command"] == "SideEffect")
                    .map(|command| command["value"].clone())
                    .collect();
                host.replay = Some(effects).filter(|effects| engine == Engine::Run && !effects.is_empty());
                host.deliver(&events)?.into_iter().flat_map(|frame| frame.as_array().cloned().unwrap_or_default()).collect()
            }
        };
        let actual = sorted(Value::Array(commands));
        let expected: Value = step.commands.as_array().into_iter().flatten().map(|command| trace_command(command, engine)).collect();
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

fn trace_command(command: &Value, engine: Engine) -> Value {
    let mut result = command.clone();
    if let Some(fields) = result.as_object_mut() {
        fields.shift_remove("at");
    }
    let Some(fields) = result.as_object_mut().filter(|_| engine == Engine::Model) else {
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
