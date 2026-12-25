use crate::cache;
use crate::checks::{self, Audited, no_php_error, starts};
use crate::compiler::guesses::AT_MOST;
use crate::error::{Error, Result, caught};
use crate::lint::{LintReport, lint_each};
use crate::model::{Classed, cores, declared_messages, units};
use crate::open::Open;
use crate::options::{Alternatives, Standard};
use crate::report::{NOT_RUN, escaped, not_holding, possible_count};
use crate::rules::{BOUND_ADVICE, listed, unproven};
use crate::unknown_data::{is_unknown, shown};
use crate::unknown_inputs::{UnknownInputs, shown_arguments, shown_result};
use crate::{Model, ModelOptions, Outcome, Project, Verdict};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

mod cancelled;
mod deepen;
mod endless;
mod known;
mod ladder;
mod pairs;
mod second;
#[cfg(test)]
mod stalled;
mod worlds;

#[cfg(test)]
pub(crate) use worlds::audit_world;

use cancelled::SecondWorld;
pub(crate) use deepen::Deepening;
use deepen::told;
use endless::ends_only_after_a_cancellation;
use known::add_known_messages;
use ladder::Claim;
use pairs::add_pairs;
use worlds::World;
pub(crate) use worlds::Worlds;

const STACK_OF_THE_MAIN_THREAD: usize = 8 * 1024 * 1024;
const TIMES: &str = "audit-milliseconds.json";
const FIRST_BOUND: usize = 8;
pub(crate) const AUDIT_BATCH_SIZE: usize = 2;
const LAST_BOUND: usize = 512;
pub(crate) const RUN_LIMITS_PER_CLASS: u32 = 3;
const NO_WORKFLOW: &str = "The project has no concrete workflow class. The tool searches the autoload paths of composer.json and the other folders of the project. It does not search vendor, test and stub folders and folders with a composer.json of their own. Give the project directory of a class with the attribute #[WorkflowInterface], or add its file to autoload in composer.json.";
const CANCELLATION_HINT: &str = "The class handles a cancellation. Run check with the option cancellable.";
const COMBINATIONS: &str = "each combination of the parameters of a message";
const DROPPED: &str = "each array with an element, enum case and int value that the tool dropped at the limit";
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
    let mut claimed: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    let mut not_run: BTreeMap<BTreeSet<String>, Vec<String>> = BTreeMap::new();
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
        let size = std::fs::metadata(directory.join(&file)).map_or(0, |metadata| metadata.len());
        classes.push(json!({"class": class, "file": file, "findings": [], "outcomes": []}));
        jobs.push((class, path, refused, size));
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
    let linted = thread::scope(|scope| {
        let classes_to_lint: Vec<_> = jobs.iter().map(|(class, ..)| class.as_str()).collect();
        let lint = scope.spawn(move || lint_each(directory, &classes_to_lint));
        let mut threads = Vec::new();
        for _ in 0..units.min(cores()) {
            let thread = thread::Builder::new().stack_size(STACK_OF_THE_MAIN_THREAD);
            let run = || {
                let mut done = Vec::new();
                while let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (class, path, refused, _) = &jobs[index];
                    let class_started = Instant::now();
                    let project = || Project::from_index(Arc::clone(&shared));
                    let result = refused.clone().map_or_else(|| caught(|| checked(&project(), class, path, &options, seconds)), Err);
                    done.push((index, result, class_started.elapsed()));
                }
                done
            };
            threads.push(thread.spawn_scoped(scope, run).unwrap());
        }
        for (index, result, elapsed) in threads.into_iter().flat_map(|thread| thread.join().unwrap()) {
            let report = &mut classes[index];
            report["seconds"] = json!(rounded(elapsed));
            measured.insert(jobs[index].0.clone(), json!(u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)));
            match result {
                Ok((bound, outcomes, combined, world, held, uncovered, claims)) => {
                    if !claims.is_empty() {
                        *claimed.entry(claims).or_insert(0) += 1;
                    }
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
                    if let Some(outcome) = outcomes.first().filter(|outcome| !outcome.library_calls.is_empty()) {
                        report["libraryCalls"] = json!(outcome.library_calls);
                        let names: BTreeSet<String> = outcome.library_calls.iter().map(|call| call.call.clone()).collect();
                        not_run.entry(names).or_default().push(jobs[index].0.clone());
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

        lint.join().unwrap()
    });
    let findings = add_findings(&mut classes, linted);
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
        lines.push(format!("{}   {}", text(&report["class"]), text(&report["file"])));
        if let Some(uncovered) = report["uncovered"].as_array() {
            lines.push(format!("  World: {}", world_line(&report["world"])));
            let uncovered: Vec<&str> = uncovered.iter().map(text).collect();
            lines.push(format!("  Not covered: {}", if uncovered.is_empty() { NOTHING.to_string() } else { uncovered.join(", ") }));
        }
        for finding in report["findings"].as_array().into_iter().flatten() {
            lines.push(format!(
                "  {}: Workflow code uses {} ({}) in {}:{}.",
                if finding["possible"] == true { "possible finding" } else { "finding" },
                text(&finding["construct"]),
                text(&finding["reason"]),
                text(&finding["file"]),
                finding["line"]
            ));
        }
        lines.extend(report["notLinted"].as_str().map(|reason| format!("  not linted: {reason}")));
        lines.extend(shown);
        lines.extend(report["assumptions"].as_array().into_iter().flatten().map(|assumption| format!("  assumption: {}", text(assumption))));
    }
    let equal_claims: String = claimed
        .iter()
        .filter(|(_, count)| **count > 1)
        .map(|(claims, count)| format!("{count} checks {} hold if {}.\n", no_php_error::NAME, listed(claims)))
        .collect();
    let calls: String = not_run
        .iter()
        .map(|(names, classes)| {
            let place = if let [class] = &classes[..] { class.clone() } else { format!("{} classes", classes.len()) };
            format!("{NOT_RUN} in {place}: {}.\n", listed(&Vec::from_iter(names.clone())))
        })
        .collect();
    let shown: Vec<String> = lines.iter().map(|line| escaped(line)).collect();
    let text = format!(
        "{}\n\n{equal_claims}{calls}{} classes: {} checked, {refused} refused, {findings} findings, {violated} violated, {undetermined} undetermined{}",
        shown.join("\n"),
        classes.len(),
        classes.len() - refused,
        possible_count(possible)
    );

    Ok((json!({"classes": classes, "summary": summary}), text))
}

fn add_findings(classes: &mut [Value], linted: Result<Vec<LintReport>>) -> usize {
    let not_checked = |lint: &LintReport| lint.not_checked.first().map(|class| class.message.clone());
    let each: Vec<_> = match linted {
        Ok(linted) => linted.into_iter().map(|lint| (not_checked(&lint), lint.findings)).collect(),
        Err(error) => classes.iter().map(|_| (Some(error.to_string()), vec![])).collect(),
    };
    let count = each.iter().map(|(_, findings)| findings.len()).sum();
    for (report, (not_checked, findings)) in classes.iter_mut().zip(each) {
        report["findings"] = json!(findings);
        if let Some(reason) = not_checked.filter(|_| report["error"].is_null()) {
            report["notLinted"] = json!(reason);
        }
    }

    count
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

type Checked = (Option<usize>, Vec<Outcome>, bool, ModelOptions, Value, Vec<String>, Vec<String>);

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
    let mut worlds = Worlds::of(project, class, options)?;
    let climbed = Deepening { worlds: &mut worlds, first: 0, path, is_cut: false, seconds }.climb(ModelOptions::clone)?;
    let (first, bound, never_finishes) = (climbed.world, climbed.bound, climbed.never_finishes);
    let has_answer = |claim: &&Claim| !matches!(claim.outcome.verdict, Verdict::Undetermined | Verdict::Error);
    worlds.needed = climbed.claims.iter().filter(has_answer).map(|claim| claim.world).max().unwrap_or(first);
    let mut outcomes = told(climbed.claims, first, &worlds);
    let World { options: checked_world, model, combined, uncovered, left_out, .. } = &worlds.entered[first];
    let (checked_world, combined, mut uncovered, left_out) = (checked_world.clone(), *combined, uncovered.clone(), left_out.clone());
    if bound.is_none() {
        uncovered.retain(|input| !model.bounded_loops.contains(input));
        outcomes.iter_mut().for_each(|outcome| outcome.assumptions.retain(|assumption| !assumption.starts_with(AT_MOST)));
    }
    let claims_of_the_model = model.unproven.clone();
    let (is_versioned, cancels, handles_cancellation) = (model.versioned, model.cancels, model.handles_cancellation);
    let held = inputs(project, class, model, &checked_world)?;
    let mut not_held = other_values(model, &checked_world);
    if outcomes.iter().any(limited) {
        add_known_messages(project, class, &path.join(KNOWN_MESSAGES), options, seconds, &left_out, &mut outcomes)?;
    } else if not_held.iter().any(|text| [OTHER_INTS, LONGER_ARRAYS].contains(&text.as_str())) {
        add_pairs(project, class, &path.join(PAIRS), options, seconds, &mut outcomes)?;
    }
    let mut audited = Audited {
        worlds: &mut worlds,
        first,
        path,
        options: &checked_world,
        is_versioned,
        never_finishes,
        seconds,
        left_out: &left_out,
        uncovered: &uncovered,
    };
    for outcome in &mut outcomes {
        checks::read(&mut audited, outcome)?;
    }
    let is_unproven = |outcome: &Outcome| outcome.check == no_php_error::NAME && outcome.message == Some(unproven(&claims_of_the_model));
    let claims = if outcomes.iter().any(is_unproven) { claims_without_places(&claims_of_the_model) } else { vec![] };
    let gets_cancellation = handles_cancellation && !outcomes.iter().any(limited);
    if cancels && !gets_cancellation {
        for outcome in &mut outcomes {
            let starts = outcome.verdict == Verdict::Violated && outcome.check.starts_with(starts::PREFIX);
            if outcome.verdict == Verdict::Undetermined || starts {
                outcome.message = Some(format!("{} {CANCELLATION_HINT}", outcome.message.take().unwrap_or_default()));
            }
        }
    }

    if gets_cancellation {
        let is_cut = outcomes.iter().any(needs_operations);
        let mut second = SecondWorld { worlds: &mut worlds, first, path: path.join(AFTER_CANCEL), is_cut, seconds };
        second.add_starts(&mut outcomes)?;
        outcomes.extend(second.after_cancel()?);
        ends_only_after_a_cancellation(&mut worlds, first, path, &mut outcomes, seconds)?;
        not_held.push(OTHER_CANCELLATIONS.into());
        if !checked_world.failures.is_empty() {
            not_held.push(CANCELLATION_AND_FAILURE.into());
        }
    } else if cancels {
        not_held.push(CANCELLATION.into());
    }
    if is_versioned {
        not_held.push(OTHER_VERSIONS.into());
    }
    for text in not_held {
        if !uncovered.contains(&text) {
            uncovered.push(text);
        }
    }

    Ok((bound, outcomes, combined, checked_world, held, uncovered, claims))
}

fn claims_without_places(claims: &[String]) -> Vec<String> {
    let claims = claims.iter().map(|claim| {
        let words: Vec<&str> = claim.split(' ').collect();
        let is_place = |index: usize| words.get(index).is_some_and(|word| word.contains(".php:"));
        let is_shared = |index: usize| !is_place(index) && !(words[index] == "in" && is_place(index + 1));

        (0..words.len()).filter(|index| is_shared(*index)).map(|index| words[index]).collect::<Vec<_>>().join(" ")
    });

    claims.collect::<BTreeSet<_>>().into_iter().collect()
}

pub(crate) fn without(inputs: &[String]) -> String {
    if inputs.is_empty() { String::new() } else { format!(" The world does not hold {}.", listed(inputs)) }
}

fn inputs(project: &Project, class: &str, model: &Model, world: &ModelOptions) -> Result<Value> {
    let mut held = json!({"arguments": model.arguments, "results": shown(&json!(model.results)), "failures": world.failures, "signals": world.signals, "updates": world.updates});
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
        value if is_unknown(value) => return,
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

fn limited(outcome: &Outcome) -> bool {
    outcome.open == Some(Open::Limit)
}

fn needs_operations(outcome: &Outcome) -> bool {
    outcome.open == Some(Open::Operations)
}

fn name_growing(outcome: &mut Outcome, names: &[String]) {
    let message = outcome.message.take().unwrap_or_default();
    let start = message.strip_suffix(BOUND_ADVICE).unwrap_or(&message);
    let (kind, verb) = if names.len() > 1 { ("variables", "change") } else { ("variable", "changes") };
    outcome.message = Some(format!("{start} The {kind} {} {verb} in each round of a loop, so the number of states has no limit.", listed(names)));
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
