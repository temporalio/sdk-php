use crate::api::given::Given;
use crate::breadth::Breadth;
use crate::cache;
use crate::children::spent;
use crate::error::{Error, Result, caught};
use crate::model::{Classed, STARTS, STOPPED, cores, declared_messages, units};
use crate::options::{Alternatives, Standard};
use crate::report::{escaped, not_holding, possible_count};
use crate::rules::{BOUND_ADVICE, Expression, Kind, MESSAGES_ADVICE, OPERATIONS_BOUND, Rule};
use crate::unknown_inputs::{UnknownInputs, shown_arguments, shown_result};
use crate::{Cases, Model, ModelOptions, Outcome, Project, Verdict};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

mod cancelled;
mod endless;
mod known;
mod pairs;
mod second;

use endless::ends_only_after_a_cancellation;
use known::add_known_messages;
use pairs::add_pairs;
use second::SecondWorld;

const TIMES: &str = "audit-milliseconds.json";
const FIRST_BOUND: usize = 8;
const AUDIT_BATCH_SIZE: usize = 2;
const LAST_BOUND: usize = 512;
const RUN_LIMITS_PER_CLASS: u32 = 3;
const LAST_MESSAGES: usize = 8;
const MESSAGES: &str = "Messages";
pub(crate) const CAN_FINISH: &str = "StandardCanFinish";
pub(crate) const FINISHES: &str = "StandardFinishes";
const RUNNING: &str = "running";
const NO_WORKFLOW: &str = "The project has no concrete workflow class. The tool searches the autoload paths of composer.json and the other folders of the project. It does not search vendor, test and stub folders and folders with a composer.json of their own. Give the project directory of a class with the attribute #[WorkflowInterface], or add its file to autoload in composer.json.";
const CANCELLATION_HINT: &str = "The class handles a cancellation. Run check with the option cancellable.";
const COMBINATIONS: &str = "each combination of the parameters of a message";
const DROPPED: &str = "each array with an element, enum case and int value that the tool dropped at the limit";
const MINIMUM_VERSIONS: &str = "MinimumVersions";
const OTHER_INTS: &str = "other int values";
const OTHER_STRINGS: &str = "other strings";
const LONGER_ARRAYS: &str = "other elements of an array input";
const CANCELLATION: &str = "a cancellation request";
const OTHER_CANCELLATIONS: &str =
    "a cancellation request for the checks other than StandardFinishesAfterCancel, StandardCleanupRunsAfterCancel and StandardStarts_<name>";
const CANCELLATION_AND_FAILURE: &str = "a failure of an operation in a run with a cancellation request";
const PAIRS: &str = "Pairs";
const KNOWN_MESSAGES: &str = "KnownMessages";
const AFTER_CANCEL: &str = "AfterCancel";
const OTHER_VERSIONS: &str = "the minimum version of each getVersion() call for the checks other than StandardStarts_<name>";
const FAILS: &str = "fails";
const NOTHING: &str = "nothing";
const COMBINATIONS_HINT: &str = "The world changes one parameter of a message at a time. Run check with the option signals or updates for all combinations.";

pub fn audit(directory: &Path, output: &Path, seconds: u64, memory: u32) -> Result<(Value, String)> {
    let started = Instant::now();
    let project = Project::open(directory)?;
    let mut classes = Vec::new();
    let mut jobs = Vec::new();
    let mut findings = 0;
    let workflows = project.workflows()?;
    if workflows.is_empty() {
        return Err(Error::Project(NO_WORKFLOW.into()));
    }
    std::fs::create_dir_all(output)?;
    let cache = output.join(cache::DIRECTORY);
    let times: HashMap<String, u64> = std::fs::read(cache.join(TIMES)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    for (class, (file, refused)) in workflows {
        let path = output.join(class.replace('\\', "/"));
        std::fs::create_dir_all(&path)?;
        let (items, error) = match refused.map_or_else(|| caught(|| project.lint(&class)), Err) {
            Ok(items) => (items, None),
            Err(error) => (vec![], Some(error)),
        };
        findings += items.len();
        let size = std::fs::metadata(directory.join(&file)).map_or(0, |metadata| metadata.len());
        classes.push(json!({"class": class, "file": file, "findings": items, "outcomes": []}));
        jobs.push((class, path, error, size));
    }
    let mut order: Vec<usize> = (0..jobs.len()).collect();
    order.sort_by_key(|&index| (Reverse(times.get(&jobs[index].0).copied().unwrap_or(u64::MAX)), Reverse(jobs[index].3)));
    let units = units(memory, jobs.len());
    let options = ModelOptions {
        standard: Standard::Switch(true),
        seconds: Some(seconds),
        memory: Some(memory),
        alternatives: Some(Alternatives::Types),
        parallel_checks: u32::try_from(units).unwrap_or(u32::MAX),
        cache: Some(cache.clone()),
        ..ModelOptions::default()
    };
    let shared = project.index();
    let next = AtomicUsize::new(0);
    let mut refused = 0;
    let mut violated = 0;
    let mut undetermined = 0;
    let mut possible = 0;
    let mut measured = serde_json::Map::new();
    let mut shown = vec![vec![]; jobs.len()];
    thread::scope(|scope| {
        let mut threads = Vec::new();
        for _ in 0..units.min(cores()) {
            threads.push(scope.spawn(|| {
                let mut done = Vec::new();
                while let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (class, path, error, _) = &jobs[index];
                    let class_started = Instant::now();
                    let result = match error {
                        Some(error) => Err(error.clone()),
                        None => caught(|| checked(&Project::from_index(Arc::clone(&shared)), class, path, &options, seconds)),
                    };
                    done.push((index, result, class_started.elapsed()));
                }
                done
            }));
        }
        for (index, result, elapsed) in threads.into_iter().flat_map(|thread| thread.join().unwrap()) {
            let report = &mut classes[index];
            report["seconds"] = json!(rounded(elapsed));
            measured.insert(jobs[index].0.clone(), json!(u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)));
            match result {
                Ok((bound, outcomes, combined, world, held, uncovered)) => {
                    shown[index] = not_holding(&outcomes, &world);
                    if combined {
                        report["hint"] = json!(COMBINATIONS_HINT);
                    }
                    report["world"] = held;
                    report["uncovered"] = json!(uncovered);
                    violated += outcomes.iter().filter(|outcome| outcome.verdict == Verdict::Violated).count();
                    undetermined += outcomes.iter().filter(|outcome| outcome.verdict == Verdict::Undetermined).count();
                    possible += outcomes.iter().filter(|outcome| outcome.verdict == Verdict::Possible).count();
                    report["maxOperations"] = json!(bound);
                    report["batchSize"] = json!(world.batch_size);
                    let mut assumptions: Vec<&String> = vec![];
                    for assumption in outcomes.iter().flat_map(|outcome| &outcome.assumptions) {
                        if !assumptions.contains(&assumption) {
                            assumptions.push(assumption);
                        }
                    }
                    if !assumptions.is_empty() {
                        report["assumptions"] = json!(assumptions);
                    }
                    report["outcomes"] = json!(outcomes.iter().map(|outcome| Classed { class: &jobs[index].0, outcome }).collect::<Vec<_>>());
                }
                Err(error) => {
                    refused += 1;
                    shown[index] = vec![format!("  refused: {error}")];
                    report["error"] = json!(error.to_string());
                }
            }
        }
    });
    let _ = cache::put(&cache, TIMES, &[Value::Object(measured).to_string().as_bytes()]);
    let mut summary = json!({
        "classes": classes.len(),
        "checked": classes.len() - refused,
        "refused": refused,
        "findings": findings,
        "violated": violated,
        "undetermined": undetermined,
        "seconds": rounded(started.elapsed())
    });
    if possible > 0 {
        summary["possible"] = json!(possible);
    }
    let mut lines = vec![];
    for (report, shown) in classes.iter().zip(shown) {
        lines.push(format!("{}   {}   engine: model", text(&report["class"]), text(&report["file"])));
        if let Some(uncovered) = report["uncovered"].as_array() {
            lines.push(format!("  World: {}", world_line(&report["world"])));
            let uncovered: Vec<&str> = uncovered.iter().map(text).collect();
            lines.push(format!("  Not covered: {}", if uncovered.is_empty() { NOTHING.to_string() } else { uncovered.join(", ") }));
        }
        for finding in report["findings"].as_array().into_iter().flatten() {
            lines.push(format!(
                "  finding: Workflow code uses {} ({}) in {}:{}.",
                text(&finding["construct"]),
                text(&finding["reason"]),
                text(&finding["file"]),
                finding["line"]
            ));
        }
        lines.extend(shown);
        lines.extend(report["assumptions"].as_array().into_iter().flatten().map(|assumption| format!("  assumption: {}", text(assumption))));
    }
    let shown: Vec<String> = lines.iter().map(|line| escaped(line)).collect();
    let text = format!(
        "{}\n\n{} classes: {} checked, {refused} refused, {findings} findings, {violated} violated, {undetermined} undetermined{}",
        shown.join("\n"),
        classes.len(),
        classes.len() - refused,
        possible_count(possible)
    );

    Ok((json!({"classes": classes, "summary": summary}), text))
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn world_line(world: &Value) -> String {
    let call = |name: &str, given: &Value, unknown: &Value| {
        let given = given.as_array().into_iter().flatten().map(Value::to_string);
        format!("{name}({})", given.chain(shown_arguments(unknown)).collect::<Vec<_>>().join(", "))
    };
    let start = |given: &Value| call("start", given, &world["unknown"]["arguments"]);
    let starts: Vec<String> = match &world["arguments"] {
        Value::Object(tuples) => tuples.values().map(start).collect(),
        given => vec![start(given)],
    };
    let mut parts = vec![starts.join(" or ")];
    let empty = serde_json::Map::new();
    let results = world["results"].as_object().unwrap_or(&empty);
    let failures = world["failures"].as_object().unwrap_or(&empty);
    for (name, values) in results {
        let mut outcomes: Vec<String> = values.as_array().into_iter().flatten().map(Value::to_string).collect();
        if failures.contains_key(name) {
            outcomes.push(FAILS.into());
        }
        parts.push(format!("{name} returns {}", outcomes.join(" or ")));
    }
    for name in failures.keys().filter(|name| !results.contains_key(*name)) {
        let outcomes: Vec<String> = shown_result(world, name).into_iter().chain([FAILS.into()]).collect();
        parts.push(format!("{name} {}", outcomes.join(" or ")));
    }
    for (kind, key) in [("signal", "signals"), ("update", "updates")] {
        for (name, deliveries) in world[key].as_object().unwrap_or(&empty) {
            let calls: Vec<String> = deliveries.as_array().into_iter().flatten().map(|given| call(name, given, &world["unknown"][key][name])).collect();
            parts.push(format!("{kind} {}", calls.join(" or ")));
        }
    }

    parts.join("; ")
}

type Checked = (usize, Vec<Outcome>, bool, ModelOptions, Value, Vec<String>);

fn checked(project: &Project, class: &str, path: &Path, options: &ModelOptions, seconds: u64) -> Result<Checked> {
    let found = checked_in_world(project, class, path, options, seconds);
    let is_complete = |found: &Result<Checked>| found.as_ref().is_ok_and(|(_, outcomes, ..)| outcomes.iter().all(|outcome| outcome.verdict != Verdict::Error));
    let known = ModelOptions { known_messages: true, ..options.clone() };
    if is_complete(&found) || declared_messages(project, class, &known).is_ok_and(|(.., left_out)| left_out.is_empty()) {
        return found;
    }
    let without_unknown_messages = checked_in_world(project, class, path, &known, seconds);

    if is_complete(&without_unknown_messages) { without_unknown_messages } else { found }
}

fn checked_in_world(project: &Project, class: &str, path: &Path, options: &ModelOptions, seconds: u64) -> Result<Checked> {
    let wide = ModelOptions { batch_size: AUDIT_BATCH_SIZE, ..options.clone() };
    let (mut world, mut model, combined, mut uncovered, left_out) = audit_world(project, class, &wide)?;
    let (mut bound, mut outcomes) = deepen(project, class, path, &world, seconds)?;
    let mut violated = vec![];
    if outcomes.iter().any(limited) {
        violated = violations(outcomes, &model);
        (world, model, ..) = audit_world(project, class, options)?;
        (bound, outcomes) = deepen(project, class, path, &world, seconds)?;
    }
    let mut held = inputs(project, class, &model, &world)?;
    let mut not_held = other_values(&model, &world);
    let mut checked_world = world;
    if !outcomes.iter().any(limited) {
        if not_held.iter().any(|text| [OTHER_INTS, LONGER_ARRAYS].contains(&text.as_str())) {
            add_pairs(&SecondWorld { project, class, path: path.join(PAIRS), is_cut: false, seconds }, options, &mut outcomes)?;
        }
    } else {
        let (small, small_model, _, small_uncovered, _) = audit_world(project, class, &ModelOptions { breadth: Breadth::Small, ..options.clone() })?;
        if small_model.module != model.module {
            (bound, outcomes) = deepen(project, class, path, &small, seconds)?;
            uncovered = [small_uncovered, vec![DROPPED.into()]].concat();
            held = inputs(project, class, &small_model, &small)?;
            not_held = other_values(&small_model, &small);
            checked_world = small;
        }
        if outcomes.iter().any(limited) {
            add_known_messages(&SecondWorld { project, class, path: path.join(KNOWN_MESSAGES), is_cut: false, seconds }, options, &left_out, &mut outcomes)?;
        }
    }
    for found in violated {
        if let Some(outcome) = outcomes.iter_mut().find(|outcome| outcome.check == found.check) {
            *outcome = found;
        }
    }
    if model.versioned {
        let violated: Vec<String> = outcomes
            .iter()
            .filter(|outcome| outcome.verdict == Verdict::Violated && outcome.check.starts_with(STARTS))
            .map(|outcome| outcome.check.clone())
            .collect();
        for name in violated {
            let old = ModelOptions { minimum_versions: Some(name.clone()), ..checked_world.clone() };
            let (_, found) = deepen(project, class, &path.join(MINIMUM_VERSIONS), &old, seconds)?;
            if let (Some(found), Some(outcome)) =
                (found.into_iter().find(|found| found.verdict == Verdict::Holds), outcomes.iter_mut().find(|outcome| outcome.check == name))
            {
                *outcome = found;
            }
        }
    }
    let handlers = !checked_world.signals.is_empty() || !checked_world.updates.is_empty();
    if (handlers || !left_out.is_empty())
        && let Some(outcome) =
            outcomes.iter_mut().find(|outcome| outcome.check == CAN_FINISH && (outcome.verdict == Verdict::Violated || needs_messages(outcome)))
    {
        let (messages, finish) = more_messages(project, class, &path.join(MESSAGES), &checked_world, seconds)?;
        if let Some(finish) = finish {
            *outcome = finish;
        } else {
            outcome.verdict = Verdict::Undetermined;
            let budget = if handlers { format!(" with maxMessages = {messages}") } else { String::new() };
            outcome.message = Some(format!("No run of the workflow finishes in the world of the audit{budget}.{}", without(&left_out)));
        }
    }
    if !left_out.is_empty()
        && let Some(outcome) = outcomes.iter_mut().find(|outcome| outcome.check == FINISHES && outcome.verdict == Verdict::Violated)
        && outcome.trace.last().is_some_and(|step| step.status == RUNNING)
    {
        outcome.verdict = Verdict::Undetermined;
        outcome.message = Some(format!("A run of the workflow does not finish in the world of the audit.{}", without(&left_out)));
    }
    if !uncovered.is_empty() {
        let inputs = listed(&uncovered);
        for outcome in outcomes.iter_mut().filter(|outcome| outcome.verdict == Verdict::Violated && outcome.check.starts_with(STARTS)) {
            let name = &outcome.check[STARTS.len()..];
            outcome.verdict = Verdict::Undetermined;
            outcome.message = Some(format!("No run starts {name} in the world of the audit. The world does not hold {inputs}."));
        }
    }
    let gets_cancellation = model.handles_cancellation && !outcomes.iter().any(limited);
    if model.cancels && !gets_cancellation {
        for outcome in &mut outcomes {
            let starts = outcome.verdict == Verdict::Violated && outcome.check.starts_with(STARTS);
            if outcome.verdict == Verdict::Undetermined || starts {
                outcome.message = Some(format!("{} {CANCELLATION_HINT}", outcome.message.take().unwrap_or_default()));
            }
        }
    }

    if gets_cancellation {
        let is_cut = outcomes.iter().any(needs_operations);
        let second = SecondWorld { project, class, path: path.join(AFTER_CANCEL), is_cut, seconds };
        second.add_starts(&checked_world, &mut outcomes)?;
        outcomes.extend(second.after_cancel(&checked_world)?);
        ends_only_after_a_cancellation(project, class, path, &checked_world, &mut outcomes, seconds)?;
        not_held.push(OTHER_CANCELLATIONS.into());
        if !checked_world.failures.is_empty() {
            not_held.push(CANCELLATION_AND_FAILURE.into());
        }
    } else if model.cancels {
        not_held.push(CANCELLATION.into());
    }
    if model.versioned {
        not_held.push(OTHER_VERSIONS.into());
    }
    for text in not_held {
        if !uncovered.contains(&text) {
            uncovered.push(text);
        }
    }

    Ok((bound, outcomes, combined, checked_world, held, uncovered))
}

fn violations(outcomes: Vec<Outcome>, model: &Model) -> Vec<Outcome> {
    let mut violated: Vec<Outcome> = outcomes.into_iter().filter(|outcome| outcome.verdict == Verdict::Violated).collect();
    for event in violated.iter_mut().filter_map(|outcome| outcome.trace.first_mut()).filter_map(|step| step.events.get_mut(0)) {
        if let Some((_, values)) = model.arguments.tuples().into_iter().find(|(name, _)| *name == event["arguments"].as_str()) {
            event["arguments"] = json!(values);
        }
    }

    violated
}

fn more_messages(project: &Project, class: &str, path: &Path, world: &ModelOptions, seconds: u64) -> Result<(usize, Option<Outcome>)> {
    let started = spent();
    let budget = Duration::from_secs(seconds) * RUN_LIMITS_PER_CLASS;
    let mut messages = world.max_messages;
    let finish = Rule { given: None, kind: Kind::Reachable(Expression::Finished) };
    let only_finish = ModelOptions { standard: Standard::Switch(false), rules: [(CAN_FINISH.to_string(), finish)].into(), ..world.clone() };
    while (!world.signals.is_empty() || !world.updates.is_empty()) && messages < LAST_MESSAGES && spent() - started < budget {
        let more = (messages * 2).min(LAST_MESSAGES);
        let (_, outcomes) = deepen(project, class, path, &ModelOptions { max_messages: more, ..only_finish.clone() }, seconds)?;
        match outcomes.into_iter().next() {
            Some(outcome) if outcome.verdict == Verdict::Holds => return Ok((more, Some(outcome))),
            Some(outcome) if outcome.verdict == Verdict::Violated => messages = more,
            _ => break,
        }
    }

    Ok((messages, None))
}

fn without(inputs: &[String]) -> String {
    if inputs.is_empty() { String::new() } else { format!(" The world does not hold {}.", listed(inputs)) }
}

fn inputs(project: &Project, class: &str, model: &Model, world: &ModelOptions) -> Result<Value> {
    let mut held =
        json!({"arguments": model.arguments, "results": model.results, "failures": world.failures, "signals": world.signals, "updates": world.updates});
    let given = model.arguments.tuples().into_iter().map(|(_, given)| given).min_by_key(|given| given.len()).unwrap_or_default();
    let unknown = UnknownInputs::find(project, class, world, given, &model.unknown)?;
    if unknown != UnknownInputs::default() {
        held["unknown"] = json!(unknown);
    }

    Ok(held)
}

fn other_values(model: &Model, world: &ModelOptions) -> Vec<String> {
    let mut values: Vec<&Value> = model.arguments.tuples().into_iter().flat_map(|(_, values)| values).collect();
    values.extend(model.results.values().flatten());
    values.extend(world.signals.values().chain(world.updates.values()).flatten().flatten());
    let mut texts = vec![];
    for value in values {
        value_kinds(value, &mut texts);
    }
    [OTHER_INTS, OTHER_STRINGS, LONGER_ARRAYS].into_iter().filter(|text| texts.contains(text)).map(String::from).collect()
}

fn value_kinds(value: &Value, texts: &mut Vec<&'static str>) {
    let text = match value {
        Value::Number(number) if number.is_i64() || number.is_u64() => OTHER_INTS,
        Value::String(_) => OTHER_STRINGS,
        Value::Array(items) => {
            for item in items {
                value_kinds(item, texts);
            }
            LONGER_ARRAYS
        }
        Value::Object(fields) if fields.contains_key("name") && fields.keys().all(|key| key == "name" || key == "value") => return,
        Value::Object(fields) => {
            for field in fields.values() {
                value_kinds(field, texts);
            }
            return;
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => return,
    };
    if !texts.contains(&text) {
        texts.push(text);
    }
}

type World = (ModelOptions, Model, bool, Vec<String>, Vec<String>);

fn audit_world(project: &Project, class: &str, options: &ModelOptions) -> Result<World> {
    let (messages, combined, capped, left_out) = declared_messages(project, class, options)?;
    let model = Model::convert(project, class, &messages)?;
    let world = ModelOptions { failures: model.results.keys().chain(&model.unknown).map(|name| (name.clone(), vec![Given::default()])).collect(), ..messages };
    let mut uncovered: Vec<String> = combined.then(|| COMBINATIONS.to_string()).into_iter().chain(left_out.iter().cloned()).collect();
    uncovered.extend(model.fixed_inputs.iter().chain(&model.bounded_loops).cloned());
    for enumeration in model.capped.iter().chain(&capped) {
        let input = format!("each case of {enumeration} between its first and its last case");
        if !uncovered.contains(&input) {
            uncovered.push(input);
        }
    }

    Ok((world, model, combined, uncovered, left_out))
}

fn limited(outcome: &Outcome) -> bool {
    outcome.verdict == Verdict::Undetermined && outcome.message.as_ref().is_some_and(|message| message.starts_with(STOPPED))
}

fn needs_messages(outcome: &Outcome) -> bool {
    outcome.message.as_ref().is_some_and(|message| message.ends_with(MESSAGES_ADVICE))
}

fn needs_operations(outcome: &Outcome) -> bool {
    outcome.verdict == Verdict::Undetermined && outcome.message.as_ref().is_some_and(|message| message.contains(OPERATIONS_BOUND))
}

fn listed(items: &[String]) -> String {
    match items {
        [.., last] if items.len() > 1 => format!("{} and {last}", items[..items.len() - 1].join(", ")),
        _ => items.concat(),
    }
}

fn deepen(project: &Project, class: &str, path: &Path, options: &ModelOptions, seconds: u64) -> Result<(usize, Vec<Outcome>)> {
    let started = spent();
    let budget = Duration::from_secs(seconds) * RUN_LIMITS_PER_CLASS;
    let mut bound = FIRST_BOUND;
    let mut complete = None;
    loop {
        let round = ModelOptions { max_operations: Some(bound), without_sampling: bound > FIRST_BOUND, ..options.clone() };
        let outcomes = Cases::convert(project, class, &round)?.check(path)?;
        if outcomes.iter().any(limited) {
            return Ok(complete.unwrap_or((bound, outcomes)));
        }
        let cut = outcomes.iter().any(needs_operations);
        if bound >= LAST_BOUND {
            return Ok((bound, outcomes.into_iter().map(at_the_last_bound).collect()));
        }
        if !cut || spent() - started >= budget {
            return Ok((bound, outcomes));
        }
        complete = Some((bound, outcomes));
        bound *= 2;
    }
}

fn at_the_last_bound(mut outcome: Outcome) -> Outcome {
    if let Some(start) = outcome.message.as_deref().and_then(|message| message.strip_suffix(BOUND_ADVICE)) {
        outcome.message = Some(format!("{start} Larger bounds up to {LAST_BOUND} operations did not help."));
    }

    outcome
}

fn rounded(elapsed: Duration) -> f64 {
    (elapsed.as_secs_f64() * 10.0).round() / 10.0
}
