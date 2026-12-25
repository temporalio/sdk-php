use super::Check;
use super::HEADER;
use super::Model;
use super::NO_CHECKER;
use super::Outcome;
use super::Positions;
use super::Step;
use super::VIEW;
use super::check::loop_start;
use super::cut_loops;
use super::cut_of;
use super::is_limit;
use super::outcome::stopped;
use super::steps::steps;
use crate::checks::finishes_after_cancel;
use crate::checks::finishes_after_cancel::LOST_BY_THE_SDK;
use crate::children::spent;
use crate::compiler::Compiler;
use crate::error::{Error, Result};
use crate::model::check::Bounds;
use crate::model::check::Cause;
use crate::model::check::Certainty;
use crate::model::host::host_state;
use crate::model::host::numbered;
use crate::model::limits::open_after;
use crate::model::outcome::holds;
use crate::model::places::with_place;
use crate::model::steps::choices;
use crate::open::Open;
use crate::report::plain;
use crate::routine::Block;
use crate::rules::{self, Expression, Failure, Test, Verdict};
use crate::value::parse_value;
use crate::{state, tla};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

pub(super) const RUNTIME: &str = include_str!("../../runtime/MergedRuntime.tla");
pub(super) const CLOSES: &str = "Closes";
pub(super) const OPEN: &str = "open";
pub(super) const LARGEST_DEPTH: usize = 512;
const MOST_STATES: usize = 1000;
const ENDS: &str = include_str!("ends.tla");
const REPLAY: &str = include_str!("replay.tla");
const UNREPLAYED: &str = "Unreplayed";
const COMPARED_STATES: usize = 64;
const VARIABLES: &str = ".vars.";
const OWN: &str = "scopes[c]";
const TOKENS: [&str; 3] = ["\"token-", ".token", ".operationToken"];
const ERROR: &str = "error";
const ANSWER: char = '?';
const OWN_ANSWER: &str = "<<c, \"";
const SHARED_ANSWER: &str = "<<0, \"";
const FORGET: &str = "Forget(";
const SMALL: &str = "Small";
const MORE_STATES: usize = 1000;
const MORE_TASKS: usize = 64;
const EACH_LOOP: &str = "Each loop of the workflow ends";

#[derive(Default)]
pub(crate) struct Merged {
    pub outcomes: Vec<Outcome>,
    pub never_finishes: bool,
    pub growing: Vec<String>,
}

pub(super) fn definitions(compiler: &Compiler, blocks: &[String], named: &[&str], starts: &[String]) -> String {
    let blocks: Vec<&Block> = blocks.iter().map(|name| &compiler.blocks[name]).collect();
    let shared = shared(compiler, &blocks);
    let live = live(&blocks);
    let mut points: HashMap<&str, HashSet<String>> = HashMap::new();
    for block in blocks.iter().filter(|block| field(block, "do") == "yield") {
        for target in &block.targets {
            points.entry(target).or_default().extend(carried(block, target, &live[target.as_str()]));
        }
    }
    let points: Vec<String> =
        points.into_iter().filter(|(_, names)| !names.is_empty()).map(|(point, names)| format!("{point} |-> {}", names_set(names))).collect();
    let points = record(points);

    let texts: Vec<String> = blocks.iter().map(|block| block.render()).collect();
    let entries = compiler.routines.iter().map(|routine| routine.entry.as_str()).filter(|entry| !starts.iter().any(|start| calls(start, entry)));
    let shared_answers: HashSet<String> = texts.iter().flat_map(|text| answers(text, SHARED_ANSWER)).collect();
    let lasting = entries.flat_map(|entry| live[entry].iter().filter(|name| shared_answers.contains(*name)).cloned());
    let lasting = lasting.chain(texts.iter().flat_map(|text| asked_by_conditions(text)));
    let counters: HashSet<String> = compiler.counters.iter().map(|(name, start)| format!("{name} |-> {start}")).collect();

    [
        format!("Live == {points}"),
        format!("Choosing == {}", tla::boolean(compiler.chooses)),
        format!("Lasting == {}", names_set(lasting.collect())),
        format!("OwnAnswers == {}", names_set(texts.iter().flat_map(|text| answers(text, OWN_ANSWER)).collect())),
        format!("Counters == {}", record(counters.into_iter().collect())),
        format!("Shared == {}", names_set(shared)),
        format!("Counted == {}", tla::set(named.iter().map(|name| tla::string(name)))),
        format!("{CLOSES} == TLCGet(\"level\") <= {LARGEST_DEPTH} /\\ TLCGet(\"distinct\") <= {MOST_STATES}"),
    ]
    .join("\n\n")
}

pub(super) fn clear_dead_slots(compiler: &mut Compiler, names: &[String]) {
    let blocks: Vec<&Block> = names.iter().map(|name| &compiler.blocks[name]).collect();
    let shared = shared(compiler, &blocks);
    let live = live(&blocks);
    let assigned = assigned(&blocks);
    let mut dead: Vec<(String, String)> = vec![];
    for block in blocks.iter().filter(|block| field(block, "do") == "yield") {
        let kept: HashSet<String> = block.targets.iter().flat_map(|target| carried(block, target, &live[target.as_str()])).collect();
        let mut slots: Vec<&String> =
            assigned[block.name.as_str()].iter().filter(|slot| !slot.starts_with(ANSWER) && !kept.contains(*slot) && !shared.contains(*slot)).collect();
        slots.sort();
        if !slots.is_empty() {
            let cleared: Vec<String> = slots.iter().map(|slot| format!("!.{OWN}{VARIABLES}{slot} = Null")).collect();
            dead.push((block.name.clone(), cleared.join(", ")));
        }
    }
    for (name, cleared) in dead {
        for (_, value) in compiler.blocks[&name].exit.iter_mut().filter(|(field, _)| *field == "state") {
            *value = format!("[{value} EXCEPT {cleared}]");
        }
    }
}

fn shared(compiler: &Compiler, blocks: &[&Block]) -> HashSet<String> {
    let texts = blocks.iter().map(|block| block.render()).chain(compiler.conditions.values().cloned());

    texts.flat_map(|text| variables(&text).filter(|(own, _)| !own).map(|(_, name)| name).collect::<Vec<_>>()).collect()
}

fn assigned<'a>(blocks: &[&'a Block]) -> HashMap<&'a str, HashSet<String>> {
    let mut assigned: HashMap<&str, HashSet<String>> = blocks.iter().map(|block| (block.name.as_str(), uses(block).1)).collect();
    loop {
        let mut changed = false;
        for block in blocks {
            let into = Some(field(block, "into").to_string()).filter(|name| !name.is_empty());
            let names: Vec<String> = assigned[block.name.as_str()].iter().cloned().chain(into).collect();
            for target in &block.targets {
                let known = assigned.get_mut(target.as_str()).expect("a reachable block");
                let size = known.len();
                known.extend(names.iter().cloned());
                changed |= known.len() != size;
            }
        }
        if !changed {
            return assigned;
        }
    }
}

fn record(mut fields: Vec<String>) -> String {
    fields.sort();

    if fields.is_empty() { "<<>>".into() } else { format!("[{}]", fields.join(", ")) }
}

fn calls(start: &str, entry: &str) -> bool {
    start.split(|symbol: char| !symbol.is_ascii_alphanumeric() && symbol != '_').any(|word| word.strip_prefix("New_") == Some(entry))
}

fn answers(text: &str, key: &str) -> Vec<String> {
    text.split(key).skip(1).filter_map(|rest| Some(format!("{ANSWER}{}", rest.split_once('"')?.0))).collect()
}

fn asked_by_conditions(text: &str) -> Vec<String> {
    text.match_indices("\", shared |-> TRUE").filter_map(|(end, _)| Some(format!("{ANSWER}{}", text[..end].rsplit_once('"')?.1))).collect()
}

fn forgotten(names: &str) -> impl Iterator<Item = String> {
    names.split('"').skip(1).step_by(2).map(|name| format!("{ANSWER}{name}"))
}

fn names_set(names: HashSet<String>) -> String {
    let mut names: Vec<String> = names.into_iter().map(|name| tla::string(&name)).collect();
    names.sort();

    tla::set(names)
}

fn field<'a>(block: &'a Block, name: &str) -> &'a str {
    block.exit.iter().find(|(field, _)| *field == name).map_or("", |(_, value)| value.trim_matches('"'))
}

fn carried(block: &Block, target: &str, live: &HashSet<String>) -> HashSet<String> {
    let written = if field(block, "catch") == target { ERROR } else { field(block, "into") };

    live.iter().filter(|name| *name != written).cloned().collect()
}

fn live<'a>(blocks: &[&'a Block]) -> HashMap<&'a str, HashSet<String>> {
    let uses: Vec<(HashSet<String>, HashSet<String>)> = blocks.iter().map(|block| uses(block)).collect();
    let mut live: HashMap<&str, HashSet<String>> = blocks.iter().map(|block| (block.name.as_str(), HashSet::new())).collect();
    loop {
        let mut changed = false;
        for (block, (read, written)) in blocks.iter().zip(&uses).rev() {
            let after = block.targets.iter().flat_map(|target| carried(block, target, &live[target.as_str()]));
            let names: HashSet<String> = after.filter(|name| !written.contains(name)).chain(read.iter().cloned()).collect();
            if names.len() != live[block.name.as_str()].len() {
                live.insert(&block.name, names);
                changed = true;
            }
        }
        if !changed {
            return live;
        }
    }
}

fn uses(block: &Block) -> (HashSet<String>, HashSet<String>) {
    let mut read = HashSet::new();
    let mut written: HashSet<String> = block.forgets.iter().flat_map(|names| forgotten(names)).collect();
    for text in block.steps.iter().chain(block.exit.iter().map(|(_, value)| value)) {
        read.extend([OWN_ANSWER, SHARED_ANSWER].iter().flat_map(|key| answers(text, key)).filter(|name| !written.contains(name)));
        let forget = text.split_once(FORGET).and_then(|(_, rest)| rest.strip_suffix("})")?.rsplit_once(", {"));
        written.extend(forget.iter().flat_map(|(_, names)| forgotten(names)));
        let text = forget.map_or(text.as_str(), |(value, _)| value);
        let assigned = text.split_once(&format!(" EXCEPT !.{OWN}{VARIABLES}")).and_then(|(start, rest)| {
            let (name, value) = rest.split_once(" = ")?;
            (!start.contains(['(', ',']) && start.matches('[').count() == 1 && is_name(name) && !value.contains('@')).then_some((name, value))
        });
        let rest = assigned.map_or(text, |(_, value)| value);
        read.extend(variables(rest).filter(|(own, _)| *own).map(|(_, name)| name).filter(|name| !written.contains(name)));
        if rest.contains(&format!("{OWN}.{ERROR}")) {
            read.insert(ERROR.into());
        }
        written.extend(assigned.map(|(name, _)| name.to_string()));
    }

    (read, written)
}

fn is_name(text: &str) -> bool {
    text.chars().all(|symbol| symbol.is_ascii_alphanumeric() || symbol == '_')
}

fn variables(text: &str) -> impl Iterator<Item = (bool, String)> {
    text.match_indices(VARIABLES).filter(|(start, _)| !text[..*start].ends_with("closure")).map(|(start, _)| {
        let name = text[start + VARIABLES.len()..].chars().take_while(|symbol| symbol.is_ascii_alphanumeric() || *symbol == '_').collect();
        (text[..start].ends_with(OWN), name)
    })
}

impl Model {
    pub(crate) fn merge(&self, directory: &Path, deadline: Option<Duration>) -> Result<Merged> {
        if TOKENS.iter().any(|token| self.module.contains(token)) {
            return Ok(Merged::default());
        }
        self.set_deadline(if self.late { Some(spent()) } else { deadline });
        let mut merged = self.merged_outcomes(directory, &self.module, &self.checks.iter().collect::<Vec<_>>())?;
        let has_a_failure = |outcome: &Outcome| {
            let mut events = outcome.trace.iter().flat_map(|step| step.events.as_array().into_iter().flatten());
            outcome.verdict == Verdict::Possible && events.any(|event| event["event"] == "reply" && event["ok"] == false)
        };
        let checks: Vec<&Check> =
            self.checks.iter().zip(&merged.outcomes).filter(|(check, outcome)| check.holds && has_a_failure(outcome)).map(|(check, _)| check).collect();
        if let Some(assumed) = self.assumed_failures.as_ref().filter(|_| !checks.is_empty()) {
            let certain = self.merged_outcomes(&directory.join("Certain"), &assumed.certain(&self.module), &checks)?;
            for other in certain.outcomes.into_iter().filter(|other| matches!(other.verdict, Verdict::Violated | Verdict::Possible)) {
                merged.outcomes.iter_mut().filter(|outcome| outcome.check == other.check).for_each(|outcome| *outcome = other.clone());
            }
        }

        Ok(merged)
    }

    fn merged_outcomes(&self, directory: &Path, module: &str, checks: &[&Check]) -> Result<Merged> {
        self.save(directory)?;
        std::fs::write(directory.join(format!("{}.tla", self.name)), module)?;
        let mut answers = self.holding(directory, checks.iter().copied().filter(|check| check.holds && !check.temporal).collect());
        let finite = answers.values().any(|report| report["status"] == "ok");
        if !self.chooses && !answers.values().any(|report| is_limit(report)) {
            answers.extend(self.started(directory, finite, checks.iter().filter_map(|check| check.started.as_deref().map(|name| (*check, name))).collect()));
        }
        let mut limit = answers.values().find(|report| is_limit(report)).cloned();
        let mut known = Known::default();
        let mut merged = Merged::default();
        for check in checks.iter().copied() {
            let report = match (answers.remove(check.definition.as_str()), &limit) {
                (Some(report), _) => Ok(report),
                (None, Some(report)) if check.holds || report["status"] != OPEN => Ok(report.clone()),
                (None, _) if check.temporal => Ok(Rc::default()),
                (None, _) => self.run(directory, check, &[], true).map(Rc::new),
            };
            let outcome = report.and_then(|report| match is_limit(&report) {
                true => {
                    limit.get_or_insert_with(|| report.clone());
                    Ok(undetermined(check, self.limit_message(&report, None), Some(open_after(&report))))
                }
                false => self.merged_outcome(directory, check, &report, &mut known),
            });
            merged.outcomes.push(match outcome {
                Err(Error::Check(message)) => Outcome { verdict: Verdict::Error, ..undetermined(check, message, None) },
                outcome => outcome?,
            });
        }
        for outcome in &mut merged.outcomes {
            outcome.assumptions.splice(..0, self.assumptions.iter().cloned());
            outcome.library_calls.clone_from(&self.library_calls);
        }
        merged.never_finishes = matches!(&known.ends, Some(Ok(ends)) if ends.never.is_some());
        merged.growing = limit.filter(|report| report["status"] == OPEN).map_or(vec![], |report| growing(&report));

        Ok(merged)
    }

    fn merged_outcome(&self, directory: &Path, check: &Check, report: &Rc<Value>, known: &mut Known) -> Result<Outcome> {
        if check.name == finishes_after_cancel::NAME {
            let found = self.finishes_after_cancel(directory, check)?;
            return Ok(match found.verdict {
                Verdict::Violated => self.with_its_cause(directory, check, found)?,
                _ => found,
            });
        }
        let is_finish = matches!(&check.test, Some(Test::Exists { test: Expression::Finished, .. }));
        if check.temporal || is_finish && holds(report, check)? {
            return Ok(match self.known_ends(directory, known)? {
                Err(stop) if is_limit(stop) => undetermined(check, self.limit_message(stop, None), Some(open_after(stop))),
                Err(stop) => return Err(stopped(check, stop["message"].as_str().unwrap_or_default())),
                Ok(ends) if check.temporal => ends.finishes(check),
                Ok(ends) => ends.can_finish(check),
            });
        }
        let (report, is_possible) = match self.certain(directory, check, report, &mut HashMap::new(), &mut None)? {
            Certainty::Same => (Rc::clone(report), false),
            Certainty::Of(certain) => (certain, false),
            Certainty::ForEachAnswer | Certainty::Guessed => (Rc::clone(report), true),
        };
        if is_finish && is_possible && self.never_waits && matches!(self.known_ends(directory, known)?, Ok(Ends { lost: None, open: None, .. })) {
            return Ok(outcome(check, true, None));
        }
        let passed = holds(&report, check)? == check.holds;
        if passed == check.holds && !self.runs_to_the_end(directory, &mut known.bounds.operations)? {
            let stop = known.bounds.operations.as_ref().expect("the search for a stopped loop");
            let found = if passed { format!("The check {} found no violation.", check.name) } else { check.failure.message(&check.rule, None) };
            return Ok(match is_limit(stop) {
                true => undetermined(check, self.limit_message(stop, None), Some(open_after(stop))),
                false => undetermined(check, format!("{found} {}", rules::stopped(&cut_loops(stop, "state"))), Some(Open::Loops)),
            });
        }
        if passed && let Some((reason, open)) = self.undecided(directory, check, Verdict::Holds, &mut known.bounds)? {
            return Ok(undetermined(check, reason, open));
        }
        let moves: Vec<&str> = match report["trace"].as_array() {
            Some(trace) if (!passed && check.holds) || (passed && self.minimum_versions) || is_possible => trace.iter().skip(1).filter_map(batch).collect(),
            _ => vec![],
        };
        if moves.is_empty() {
            return Ok(outcome(check, passed, (!passed).then(|| check.failure.message(&check.rule, None))));
        }
        let trace = self.replayed(directory, &moves)?;
        let state = trace.last().map(state).unwrap_or_default();
        let values = match &check.test {
            Some(test) if check.holds => state::values(test, &host_state(&state, &self.shown, &self.positions), None),
            _ => vec![],
        };
        let trace = steps(&trace, &self.positions, self.start_values.then_some(&self.arguments));
        let rejected = self.rejected(check, Some(&state));
        let failure = rejected.as_ref().unwrap_or(&check.failure);
        let needs = self.needs(check, &trace, &state);
        if is_possible || needs.is_some() {
            return Ok(Outcome { values, ..possible(check, failure, trace, None, needs) });
        }

        Ok(Outcome { values, trace, ..outcome(check, passed, (!passed).then(|| failure.message(&check.rule, None))) })
    }

    fn with_its_cause(&self, directory: &Path, check: &Check, found: Outcome) -> Result<Outcome> {
        let report = match self.cause(directory, check, &json!({ "status": "liveness" }))? {
            Cause::Open => return Ok(found),
            Cause::Sdk => {
                let message = format!("{} {}", check.failure.message(&check.rule, None), LOST_BY_THE_SDK);
                return Ok(Outcome { message: Some(message), ..found });
            }
            Cause::Workflow(report) => report,
        };
        let entries = report["trace"].as_array().map_or(&[][..], Vec::as_slice);
        let moves: Vec<&str> = entries.iter().skip(1).filter_map(batch).collect();
        let trace = self.replayed(directory, &moves)?;
        let last = trace.last().map(state).unwrap_or_default();
        let steps = steps(&trace, &self.positions, self.start_values.then_some(&self.arguments));
        if self.needs(check, &steps, &last).is_some() {
            return Ok(found);
        }
        let last = host_state(&last, &self.shown, &self.positions);
        let values = check.test.as_ref().map_or(vec![], |test| state::values(test, &last, None));

        Ok(Outcome { values, r#loop: loop_start(&report, entries), trace: steps, ..found })
    }

    fn known_ends<'k>(&self, directory: &Path, known: &'k mut Known) -> Result<&'k std::result::Result<Ends, Value>> {
        if known.ends.is_none() {
            known.ends = Some(self.ends(directory)?);
        }

        Ok(known.ends.as_ref().expect("the ends of the graph"))
    }

    fn ends(&self, directory: &Path) -> Result<std::result::Result<Ends, Value>> {
        let mut graph = match self.graph(directory, "Ends", None, VIEW, None)? {
            Ok(graph) => graph,
            Err(stop) => return Ok(Err(stop)),
        };
        let mut renews = graph.exhausted.contains(&true) || graph.waiting.contains(&true);
        if renews || graph.has_loop() || graph.lost().contains(&true) || !graph.finished.contains(&true) || graph.stopped.contains(&true) {
            let precise = match self.graph(directory, "Ends", renews.then_some(graph.edges.len()), "", None)? {
                Err(_) if renews => {
                    renews = false;
                    self.graph(directory, "Ends", None, "", None)?
                }
                precise => precise,
            };
            graph = match precise {
                Ok(graph) => graph,
                Err(stop) => return Ok(Err(stop)),
            };
        }
        let lost = graph.lost();
        let needs_a_message: Vec<bool> = graph.exhausted.iter().zip(&lost).map(|(exhausted, lost)| *exhausted && *lost).collect();
        let stops: Vec<bool> = graph.stopped.iter().zip(&needs_a_message).map(|(stopped, needs)| *stopped || *needs).collect();
        let open = reached(&reversed(&graph.edges), &stops, &[Action::Answering, Action::Messaging]);
        let lost: Vec<bool> = lost.iter().zip(&open).map(|(lost, open)| *lost && !open).collect();
        let certain = graph.certain(&lost);
        let finishes = graph.finished.contains(&true);
        let mut ends = Ends { never: None, lost: None, assumption: None, open: None, finish: None, has_finish: finishes };
        if let Some(node) = graph.stopped.iter().position(|stopped| *stopped) {
            ends.open = Some(OpenEnd::Loops(cut_of(&graph.label(node)?.1)));
        } else if needs_a_message.contains(&true) {
            ends.open = Some(OpenEnd::Messages(self.max_messages));
        }
        if finishes && let Some(path) = shortest(&graph.edges, |node| graph.finished[node]).filter(|_| self.chooses) {
            let is_certain = shortest(&graph.edges, |node| graph.finished[node] && !graph.guessed[node]).is_some();
            let is_sure = self.never_waits && ends.open.is_none() && !lost.contains(&true);
            ends.finish = if is_certain || is_sure { None } else { Some(self.run_through(directory, &graph, &path)?.1) };
        }
        let is_certain = certain.contains(&true);
        let bad = if is_certain { &certain } else { &lost };
        if let Some(mut path) = shortest(&graph.edges, |node| bad[node]) {
            let start = walk(&graph.edges, bad, &mut path);
            let (trace, steps) = self.run_through(directory, &graph, &path)?;
            let reason = match start {
                Some(start) => {
                    let known = numbered(&state(&trace[start - 1])["operations"]).len();
                    let last = state(&trace[trace.len() - 1]);
                    let repeated = repeated(&numbered(&last["operations"])[known..], &self.positions);
                    format!(" The run repeats {repeated} for ever.{}", self.way_out(directory, &graph, path[start], renews)?)
                }
                None => String::new(),
            };
            let r#loop = start.map_or(steps.len() - 1, |start| start - 1);
            ends.never = (!finishes && ends.open.is_none()).then(|| reason.clone());
            let last = trace.last().map(state).unwrap_or_default();
            let needs = self.assumed_failures.as_ref().and_then(|assumed| assumed.needs(&steps, &last));
            ends.lost = Some(Lost { reason, trace: steps, start: r#loop, is_certain, needs });
        } else {
            ends.never = if finishes || ends.open.is_some() { None } else { Some(self.way_out(directory, &graph, 0, renews)?) };
            ends.assumption = graph.assumption()?;
        }

        Ok(Ok(ends))
    }

    fn finishes_after_cancel(&self, directory: &Path, check: &Check) -> Result<Outcome> {
        let mut graph = match self.graph(directory, "Requests", None, "", None)? {
            Ok(graph) => graph,
            Err(stop) if is_limit(&stop) => return Ok(undetermined(check, self.limit_message(&stop, None), Some(open_after(&stop)))),
            Err(stop) => return Err(stopped(check, stop["message"].as_str().unwrap_or_default())),
        };
        let ends: Vec<bool> = graph.finished.iter().zip(&graph.stopped).map(|(finished, stopped)| *finished || *stopped).collect();
        let ending = reached(&reversed(&graph.edges), &ends, &[Action::Answering]);
        let endless: Vec<bool> = graph.requested.iter().zip(ending).map(|(requested, ending)| *requested && !ending).collect();
        let certain = graph.certain(&endless);
        let is_certain = certain.contains(&true);
        let bad = if is_certain { certain } else { endless };
        let Some(mut path) = shortest(&graph.edges, |node| bad[node]) else {
            if let Some(node) = graph.stopped.iter().position(|stopped| *stopped) {
                return Ok(undetermined(check, rules::stopped(&cut_of(&graph.label(node)?.1)), Some(Open::Loops)));
            }
            graph.edges.iter_mut().zip(&graph.requested).filter(|(_, requested)| !**requested).for_each(|(edges, _)| edges.clear());
            return Ok(Outcome { assumptions: graph.assumption()?.into_iter().collect(), ..outcome(check, true, None) });
        };
        let start = walk(&graph.edges, &bad, &mut path);
        let (states, trace) = self.run_through(directory, &graph, &path)?;
        let last = states.last().map(state).unwrap_or_default();
        let needs = self.needs(check, &trace, &last);
        let last = host_state(&last, &self.shown, &self.positions);
        let values = check.test.as_ref().map_or(vec![], |test| state::values(test, &last, None));
        if !is_certain || needs.is_some() {
            return Ok(Outcome { values, ..possible(check, &check.failure, trace, start, needs) });
        }

        Ok(Outcome { r#loop: Some(start.unwrap_or(trace.len()) - 1), values, trace, ..outcome(check, false, Some(check.failure.message(&check.rule, None))) })
    }

    fn run_through(&self, directory: &Path, graph: &Graph, path: &[usize]) -> Result<(Vec<Value>, Vec<Step>)> {
        let labels = path.iter().map(|&node| graph.label(node)).collect::<std::io::Result<Vec<_>>>()?;
        let moves: Vec<&str> = labels.iter().skip(1).map(|label| label.0.as_str()).collect();
        let trace = self.replayed(directory, &moves)?;
        let steps = steps(&trace, &self.positions, self.start_values.then_some(&self.arguments));

        Ok((trace, steps))
    }

    fn way_out(&self, directory: &Path, graph: &Graph, node: usize, renews: bool) -> Result<String> {
        let fails = reached(&graph.edges, &only(graph, node), &Action::ALL).iter().zip(&graph.finished).any(|(reached, finished)| *reached && *finished);
        let label = graph.text(node)?;
        let cancels = match self.graph(directory, "Cancels", renews.then_some(graph.edges.len()), "", Some(&label))? {
            Ok(graph) => {
                let from = graph.edges[graph.wanted].iter().filter(|(_, action)| *action == Action::Cancelling).map(|(node, _)| *node);
                let mut starts = vec![false; graph.edges.len()];
                from.for_each(|node| starts[node] = true);
                Some(reached(&graph.edges, &starts, &Action::ALL).iter().zip(&graph.finished).any(|(reached, finished)| *reached && *finished))
            }
            Err(_) => None,
        };

        Ok(match (fails, cancels) {
            (true, Some(true)) => " Only a failure of an operation or a cancellation ends it.",
            (true, _) => " Only a failure of an operation ends it.",
            (false, Some(true)) => " Only a cancellation ends it.",
            (false, Some(false)) => " Nothing ends it.",
            (false, None) => " No reply and no message of the world ends it.",
        }
        .into())
    }

    fn graph(
        &self,
        directory: &Path,
        specification: &str,
        known_states: Option<usize>,
        view: &str,
        wanted: Option<&str>,
    ) -> Result<std::result::Result<Graph, Value>> {
        let file = format!("{specification}.dot");
        let arguments = ["-dump".into(), "dot,actionlabels".into(), file.clone()];
        let small = known_states
            .map_or("TRUE".into(), |known| format!("TLCGet(\"distinct\") <= {} /\\ TLCGet(\"level\") <= {}", MORE_STATES + 2 * known, MORE_TASKS + known));
        let report = self.extended(
            directory,
            specification,
            &format!("RenewsMessages == {}\n\n{SMALL} == {small}\n\n{ENDS}", tla::boolean(known_states.is_some())),
            &format!("INVARIANT {CLOSES}\nINVARIANT {SMALL}\n{view}"),
            &arguments,
        )?;
        let graph = match report["status"].as_str() {
            Some("ok") => Ok(Graph::read(&directory.join(&file), wanted)?),
            _ => Err(report),
        };

        Ok(graph)
    }

    fn replayed(&self, directory: &Path, moves: &[&str]) -> Result<Vec<Value>> {
        let body = format!("PhpNull == Null\n\nMoves == <<{}>>\n\n{REPLAY}", moves.join(", "));
        let mut report = self.extended(directory, "Replay", &body, &format!("INVARIANT {UNREPLAYED}\n"), &[])?;
        match report["trace"].take() {
            Value::Array(trace) if report["name"] == UNREPLAYED && trace.len() == moves.len() + 1 => Ok(trace),
            _ if is_limit(&report) => Err(Error::Check(self.limit_message(&report, None))),
            _ => Err(Error::Check(format!("The model does not replay a trace of the merged model. {}", report["message"].as_str().unwrap_or_default()))),
        }
    }

    fn extended(&self, directory: &Path, specification: &str, body: &str, lines: &str, arguments: &[String]) -> Result<Value> {
        let module = format!("{}_{specification}", self.name);
        let config = format!("{module}.cfg");
        std::fs::write(directory.join(format!("{module}.tla")), format!("---- MODULE {module} ----\nEXTENDS {}\n\n{body}====\n", self.name))?;
        std::fs::write(directory.join(&config), format!("SPECIFICATION {specification}\n{HEADER}{lines}"))?;
        let Some(memory) = self.checker_memory() else {
            return Ok(json!({ "status": NO_CHECKER }));
        };
        let output = self.checker(directory, &config, &module, arguments, memory)?;

        self.report(&output, true).ok_or_else(|| Error::Check(output.map(|output| output.text()).unwrap_or_default()))
    }
}

fn outcome(check: &Check, passed: bool, message: Option<String>) -> Outcome {
    Outcome {
        rule: check.rule.clone(),
        check: check.name.clone(),
        passed,
        verdict: if passed { Verdict::Holds } else { check.verdict },
        message,
        values: vec![],
        unreached: check.test.as_ref().filter(|_| !passed).and_then(Test::unreached),
        trace: vec![],
        r#loop: None,
        assumptions: vec![],
        library_calls: vec![],
        open: None,
    }
}

pub(super) fn undetermined(check: &Check, message: String, open: Option<Open>) -> Outcome {
    Outcome { verdict: Verdict::Undetermined, unreached: None, open, ..outcome(check, false, Some(message)) }
}

fn possible(check: &Check, failure: &Failure, trace: Vec<Step>, start: Option<usize>, needs: Option<String>) -> Outcome {
    let message = rules::possible(failure, check.holds, &check.name, &choices(&trace), needs);

    Outcome { verdict: Verdict::Possible, trace, r#loop: start, ..outcome(check, false, Some(message)) }
}

fn batch(entry: &Value) -> Option<&str> {
    entry["state"]["batch"].as_str()
}

fn state(entry: &Value) -> Value {
    parse_value(entry["state"]["state"].as_str().unwrap_or_default())
}

fn repeated(operations: &[(u64, &Value)], positions: &Positions) -> String {
    let mut shown: Vec<String> = vec![];
    for (_, operation) in operations {
        let text = |field: &str| operation[field].as_str().unwrap_or_default();
        if !matches!(text("kind"), "childStart" | "nexusStart") {
            let place = with_place(text("kind"), text("name"), positions);
            if !shown.contains(&place) {
                shown.push(place);
            }
        }
    }

    shown.join(", ")
}

fn growing(report: &Value) -> Vec<String> {
    let trace = report["trace"].as_array().map_or(&[][..], Vec::as_slice);
    let states: Vec<Value> = trace.iter().rev().take(COMPARED_STATES).map(state).collect();
    let points = |state: &Value| -> Vec<Value> { state["scopes"].as_array().into_iter().flatten().map(|scope| scope["wait"]["next"].clone()).collect() };
    let Some(last) = states.first().filter(|_| trace.len() > LARGEST_DEPTH) else {
        return vec![];
    };
    let rounds: Vec<&Value> = states.iter().filter(|state| points(state) == points(last)).take(3).collect();
    let [first, second, third] = rounds[..] else {
        return vec![];
    };
    let differs = |pointer: &str| {
        let values = [first, second, third].map(|state| state.pointer(pointer));
        values[0] != values[1] && values[1] != values[2] && values[0] != values[2]
    };
    let mut names = vec![];
    let scopes = first["scopes"].as_array().map_or(0, Vec::len);
    let holders = (0..scopes).map(|scope| (format!("/scopes/{scope}/vars"), "$")).chain([("/heap/0".to_string(), "$this->")]);
    for (pointer, prefix) in holders {
        for slot in first.pointer(&pointer).and_then(Value::as_object).into_iter().flat_map(|fields| fields.keys()) {
            let name = slot.rsplit_once('_').filter(|(_, number)| number.bytes().all(|byte| byte.is_ascii_digit())).map_or(slot.as_str(), |(name, _)| name);
            let shown = format!("{prefix}{name}");
            if differs(&format!("{pointer}/{slot}")) && shown != "$t" && !names.contains(&shown) {
                names.push(shown);
            }
        }
    }

    names
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Answering,
    Failing,
    Messaging,
    Cancelling,
}

impl Action {
    const ALL: [Self; 4] = [Self::Answering, Self::Failing, Self::Messaging, Self::Cancelling];
}

#[derive(Default)]
struct Known {
    ends: Option<std::result::Result<Ends, Value>>,
    bounds: Bounds,
}

struct Ends {
    never: Option<String>,
    lost: Option<Lost>,
    assumption: Option<String>,
    open: Option<OpenEnd>,
    finish: Option<Vec<Step>>,
    has_finish: bool,
}

enum OpenEnd {
    Loops(Vec<String>),
    Messages(usize),
}

impl OpenEnd {
    fn kind(&self) -> Open {
        match self {
            Self::Loops(_) => Open::Loops,
            Self::Messages(_) => Open::Messages,
        }
    }

    fn message(&self, check: &Check) -> String {
        match self {
            Self::Loops(loops) => rules::stopped(loops),
            Self::Messages(messages) => rules::unfinished(&check.failure, *messages),
        }
    }
}

struct Lost {
    reason: String,
    trace: Vec<Step>,
    start: usize,
    is_certain: bool,
    needs: Option<String>,
}

impl Ends {
    fn finishes(&self, check: &Check) -> Outcome {
        match (&self.lost, &self.open) {
            (Some(lost), _) if !lost.is_certain || lost.needs.is_some() => {
                possible(check, &check.failure, lost.trace.clone(), Some(lost.start), lost.needs.clone())
            }
            (Some(lost), _) => Outcome {
                trace: lost.trace.clone(),
                r#loop: Some(lost.start),
                ..outcome(check, false, Some(format!("{}{}", check.failure.message(&check.rule, None), lost.reason)))
            },
            (None, Some(open)) => undetermined(check, open.message(check), Some(open.kind())),
            (None, None) => Outcome { assumptions: self.assumption.iter().cloned().collect(), ..outcome(check, true, None) },
        }
    }

    fn can_finish(&self, check: &Check) -> Outcome {
        match (&self.never, &self.finish, &self.open) {
            (Some(reason), ..) => outcome(check, false, Some(format!("{}{reason}", check.failure.message(&check.rule, None)))),
            (None, Some(trace), _) => possible(check, &check.failure, trace.clone(), None, None),
            (None, None, Some(open)) if !self.has_finish => {
                Outcome { verdict: Verdict::Undetermined, open: Some(open.kind()), ..outcome(check, false, Some(open.message(check))) }
            }
            _ => outcome(check, true, None),
        }
    }
}

type Edges = Vec<Vec<(usize, Action)>>;

struct Graph {
    file: PathBuf,
    places: Vec<(u64, usize)>,
    edges: Edges,
    finished: Vec<bool>,
    waiting: Vec<bool>,
    exhausted: Vec<bool>,
    stopped: Vec<bool>,
    guessed: Vec<bool>,
    requested: Vec<bool>,
    wanted: usize,
}

impl Graph {
    fn read(path: &Path, wanted: Option<&str>) -> Result<Self> {
        let mut graph = Self {
            file: path.into(),
            places: vec![],
            edges: vec![],
            finished: vec![],
            waiting: vec![],
            exhausted: vec![],
            stopped: vec![],
            guessed: vec![],
            requested: vec![],
            wanted: 0,
        };
        let mut numbers: HashMap<i64, usize> = HashMap::new();
        let mut reader = BufReader::new(File::open(path)?);
        let mut line = String::new();
        let mut place = 0;
        loop {
            line.clear();
            let length = reader.read_line(&mut line)?;
            if length == 0 {
                return Ok(graph);
            }
            let start = place;
            place += length as u64;
            let Some((head, rest)) = line.split_once(" [label=\"") else {
                continue;
            };
            let mut number = |id: &str| -> Option<usize> {
                let next = numbers.len();
                Some(*numbers.entry(id.parse().ok()?).or_insert(next))
            };
            let (from, to) = match head.split_once(" -> ") {
                Some((from, to)) => (number(from), number(to)),
                None => (number(head), None),
            };
            let count = numbers.len();
            graph.places.resize(count, (0, 0));
            graph.edges.resize(count, vec![]);
            graph.finished.resize(count, false);
            graph.waiting.resize(count, false);
            graph.exhausted.resize(count, false);
            graph.stopped.resize(count, false);
            graph.guessed.resize(count, false);
            graph.requested.resize(count, false);
            let action = match (to, rest.split('"').next()) {
                (Some(_), Some("Answering")) => Action::Answering,
                (Some(_), Some("Failing")) => Action::Failing,
                (Some(_), Some("Messaging")) => Action::Messaging,
                (Some(_), Some("Cancelling")) => Action::Cancelling,
                (Some(_), label) => {
                    if let Some(from) = from {
                        graph.finished[from] |= label == Some("Finished");
                        graph.waiting[from] |= label == Some("Waiting");
                        graph.exhausted[from] |= label == Some("Exhausted");
                        graph.stopped[from] |= label == Some("Stopped");
                        graph.guessed[from] |= label == Some("Guessed");
                        graph.requested[from] |= label == Some("Requested");
                    }
                    continue;
                }
                (None, _) => {
                    if let Some(node) = from {
                        graph.places[node] = (start, length);
                        if wanted.is_some_and(|wanted| labelled(rest) == wanted) {
                            graph.wanted = node;
                        }
                    }
                    continue;
                }
            };
            if let (Some(from), Some(to)) = (from, to) {
                graph.edges[from].push((to, action));
            }
        }
    }

    fn lost(&self) -> Vec<bool> {
        let back = reversed(&self.edges);

        reached(&back, &self.finished, &[Action::Answering, Action::Messaging]).into_iter().map(|finishing| !finishing).collect()
    }

    fn certain(&self, lost: &[bool]) -> Vec<bool> {
        let mut certain: Vec<bool> = lost.iter().zip(&self.guessed).map(|(lost, guessed)| *lost && !guessed).collect();
        loop {
            let stays = |node: usize| {
                let mut answers = self.edges[node].iter().filter(|(_, action)| *action == Action::Answering).peekable();
                answers.peek().is_none() || answers.any(|(to, _)| certain[*to])
            };
            let next: Vec<bool> = (0..certain.len()).map(|node| certain[node] && stays(node)).collect();
            if next == certain {
                return certain;
            }
            certain = next;
        }
    }

    fn has_loop(&self) -> bool {
        let rounds = rounds(self);

        self.edges.iter().enumerate().any(|(from, edges)| edges.iter().any(|(to, _)| rounds[from] != 0 && rounds[from] == rounds[*to]))
    }

    fn text(&self, node: usize) -> std::io::Result<String> {
        let (start, length) = self.places[node];
        let mut file = File::open(&self.file)?;
        file.seek(SeekFrom::Start(start))?;
        let mut line = String::new();
        file.take(length as u64).read_to_string(&mut line)?;

        Ok(labelled(line.split_once(" [label=\"").map_or("", |(_, rest)| rest)).into())
    }

    fn label(&self, node: usize) -> std::io::Result<(String, Value)> {
        let mut text = String::new();
        let escaped = self.text(node)?;
        let mut symbols = escaped.chars();
        while let Some(symbol) = symbols.next() {
            text.push(match symbol {
                '\\' => match symbols.next() {
                    Some('n') => '\n',
                    Some(other) => other,
                    None => symbol,
                },
                symbol => symbol,
            });
        }

        Ok((variable(&text, "batch").into(), parse_value(variable(&text, "state"))))
    }

    fn assumption(&self) -> Result<Option<String>> {
        let rounds = rounds(self);
        let repeats = |from: usize, to: usize| rounds[from] != 0 && rounds[from] == rounds[to];
        let mut reasons: Vec<String> = vec![];
        for (node, edges) in self.edges.iter().enumerate() {
            if !edges.iter().any(|(to, _)| repeats(node, *to)) {
                continue;
            }
            if edges.iter().all(|(to, action)| repeats(node, *to) || *action != Action::Answering) {
                continue;
            }
            let operations = self.label(node)?.1["operations"].take();
            let operations = numbered(&operations);
            let mut replies = vec![];
            for (to, action) in edges.iter().filter(|(_, action)| *action == Action::Answering || *action == Action::Failing) {
                for event in parse_value(&self.label(*to)?.0).as_array().into_iter().flatten() {
                    replies.push((repeats(node, *to), *action, event.clone()));
                }
            }
            for (_, _, event) in replies.iter().filter(|(stays, _, event)| !stays && event["event"] == "choice") {
                let is_way_out = replies.iter().any(|(stays, _, other)| *stays && other["event"] == "choice" && other["condition"] == event["condition"]);
                let reason = rules::choice_text(event);
                if is_way_out && !reasons.contains(&reason) {
                    reasons.push(reason);
                }
            }
            for (_, _, event) in replies.iter().filter(|(stays, action, _)| !stays && *action == Action::Answering) {
                let mut staying = replies.iter().filter(|(stays, _, other)| *stays && other["id"] == event["id"]).peekable();
                let is_choice = staying.peek().is_some() && staying.all(|(_, _, other)| other["value"] != event["value"]);
                let operation = operations.iter().find(|(id, _)| event["id"].as_u64() == Some(*id)).map(|(_, operation)| *operation);
                if let Some(operation) = operation.filter(|_| is_choice) {
                    let value = event["value"].as_array().and_then(|values| values.first()).or_else(|| event["value"].as_object()?.values().next());
                    let reason = match value.map(plain) {
                        Some(value) if value != json!({ "constant": "Opaque" }) => {
                            format!("{} returns {value}", operation["name"].as_str().unwrap_or_default())
                        }
                        _ => format!("{} gives another result", operation["name"].as_str().unwrap_or_default()),
                    };
                    if !reasons.contains(&reason) {
                        reasons.push(reason);
                    }
                }
            }
        }
        reasons.sort();

        Ok(self.has_loop().then(|| match reasons.is_empty() {
            true => format!("{EACH_LOOP} at some time."),
            false => format!("{EACH_LOOP}, because {} at some time.", reasons.join(" and ")),
        }))
    }
}

fn variable<'t>(label: &'t str, name: &str) -> &'t str {
    let mut parts = label.trim_start_matches("/\\ ").split("\n/\\ ");

    parts.find_map(|part| part.strip_prefix(name)?.strip_prefix(" = ")).expect("the variable in the label")
}

fn labelled(rest: &str) -> &str {
    rest.trim_end().trim_end_matches("];").trim_end_matches(']').trim_end_matches(",style = filled").trim_end_matches('"')
}

fn only(graph: &Graph, node: usize) -> Vec<bool> {
    (0..graph.edges.len()).map(|other| other == node).collect()
}

fn reversed(edges: &Edges) -> Edges {
    let mut back = vec![vec![]; edges.len()];
    for (from, targets) in edges.iter().enumerate() {
        for (to, action) in targets {
            back[*to].push((from, *action));
        }
    }

    back
}

fn reached(edges: &Edges, starts: &[bool], actions: &[Action]) -> Vec<bool> {
    let mut found = starts.to_vec();
    let mut queue: Vec<usize> = (0..found.len()).filter(|&node| found[node]).collect();
    while let Some(node) = queue.pop() {
        for (next, _) in edges[node].iter().filter(|(_, action)| actions.contains(action)) {
            if !std::mem::replace(&mut found[*next], true) {
                queue.push(*next);
            }
        }
    }

    found
}

fn shortest(edges: &Edges, is_goal: impl Fn(usize) -> bool) -> Option<Vec<usize>> {
    let mut parents = vec![None; edges.len()];
    let mut queue = VecDeque::from([0]);
    while let Some(node) = queue.pop_front() {
        if is_goal(node) {
            let mut path = vec![node];
            while let Some(parent) = parents[*path.last()?].filter(|_| *path.last().unwrap_or(&0) != 0) {
                path.push(parent);
            }
            path.reverse();
            return Some(path);
        }
        for (next, _) in &edges[node] {
            if parents[*next].is_none() && *next != 0 {
                parents[*next] = Some(node);
                queue.push_back(*next);
            }
        }
    }

    None
}

fn walk(edges: &Edges, bad: &[bool], path: &mut Vec<usize>) -> Option<usize> {
    loop {
        let last = *path.last()?;
        let mut next = edges[last].iter().filter(|(next, action)| *action == Action::Answering && bad[*next]).map(|(next, _)| *next).peekable();
        let first = *next.peek()?;
        if let Some(start) = next.filter_map(|next| path.iter().position(|node| *node == next)).max() {
            let is_one_task = start + 1 == path.len();
            path.push(path[start]);
            return Some(if is_one_task { start } else { start + 1 });
        }
        path.push(first);
    }
}

fn rounds(graph: &Graph) -> Vec<usize> {
    let back = reversed(&graph.edges);
    let count = graph.edges.len();
    let is_end = |node: usize| graph.finished[node] || graph.waiting[node];
    let mut order = vec![];
    let mut seen: Vec<bool> = (0..count).map(is_end).collect();
    for root in 0..count {
        if std::mem::replace(&mut seen[root], true) {
            continue;
        }
        let mut stack = vec![(root, 0)];
        while let Some((node, position)) = stack.last_mut() {
            let node = *node;
            match graph.edges[node].get(*position) {
                Some((next, _)) => {
                    *position += 1;
                    if !std::mem::replace(&mut seen[*next], true) {
                        stack.push((*next, 0));
                    }
                }
                None => {
                    order.push(node);
                    stack.pop();
                }
            }
        }
    }
    let mut rounds = vec![0; count];
    for (number, root) in (1..).zip(order.into_iter().rev()) {
        let mut queue = vec![root];
        while let Some(node) = queue.pop() {
            if rounds[node] == 0 && !is_end(node) {
                rounds[node] = number;
                queue.extend(back[node].iter().map(|(from, _)| *from));
            }
        }
    }

    rounds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::{AUDIT_BATCH_SIZE, audit_world};
    use crate::children;
    use crate::options::{Alternatives, ModelOptions, Standard};
    use crate::project::Project;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    const BOTH: &str = include_str!("both.tla");
    const SAME: &str = "INVARIANT SameFacts\nINVARIANT SameBatches\nINVARIANT SameState\n";
    const EIGHT_TASKS: &str = "CONSTRAINT Short\n";
    const FIRST_BOUND: usize = 8;
    const SECONDS: u64 = 60;
    const PLACE_IN_THE_MODULE: &str = "(evaluating the expression at line";
    const WORKERS: usize = 4;

    fn world(project: &Project, class: &str, batch_size: usize) -> Result<ModelOptions> {
        let options = ModelOptions {
            batch_size,
            standard: Standard::Switch(true),
            alternatives: Some(Alternatives::Types),
            seconds: Some(SECONDS),
            memory: Some(4096),
            without_sampling: true,
            ..ModelOptions::default()
        };

        audit_world(project, class, options)
    }

    fn both(project: &Project, class: &str, world: &ModelOptions, directory: &Path, limit: &str, change: &dyn Fn(String) -> String) -> Result<Value> {
        let names = vec![crate::checks::no_php_error::NAME.into(), crate::checks::cleanup_runs_after_cancel::NAME.into()];
        let options = ModelOptions { merged: Some(names), ..world.clone() };
        let model = Model::convert(project, class, &options)?;
        model.start_deadline();
        model.save(directory)?;
        std::fs::write(directory.join("MergedRuntime.tla"), change(RUNTIME.into()))?;

        model.extended(directory, "Both", BOTH, &format!("{SAME}{limit}"), &[])
    }

    enum Compared {
        Same { states: u64, checks: usize, skipped: usize },
        Endless { states: u64, checks: usize, skipped: usize },
        Refused,
        Limited,
        Guarded,
        Different(String),
    }

    type ComparedVerdicts = std::result::Result<(Vec<Outcome>, usize, bool), Compared>;

    fn compared(project: &Project, class: &str, directory: &Path) -> Compared {
        let verdicts = |outcomes: &[Outcome]| -> Vec<(String, Verdict, Vec<String>, bool)> {
            outcomes.iter().map(|outcome| (outcome.check.clone(), outcome.verdict, outcome.values.clone(), outcome.trace.is_empty())).collect()
        };
        let compare_verdicts = |world: &ModelOptions, directory: &Path| -> Result<ComparedVerdicts> {
            let bounded = ModelOptions { max_operations: Some(FIRST_BOUND), ..world.clone() };
            let merge = |names: Vec<String>| {
                Model::convert(project, class, &ModelOptions { merged: Some(names), ..world.clone() })?
                    .merge(&directory.join("merged"), Some(spent() + Duration::from_secs(SECONDS)))
            };
            let outcomes = match Model::convert(project, class, &bounded).and_then(|model| model.check(&directory.join("plain"))) {
                Ok(outcomes) => outcomes,
                Err(error) => {
                    return Ok(Err(match merge(vec![crate::checks::no_php_error::NAME.into()]) {
                        Err(other) if other.to_string() == error.to_string() => Compared::Refused,
                        other => Compared::Different(format!("{class}: {error} and {}", other.err().map_or("no error".into(), |other| other.to_string()))),
                    }));
                }
            };
            let is_open = |outcome: &&Outcome| outcome.verdict == Verdict::Undetermined;
            let is_endless = outcomes.iter().any(|outcome| matches!(outcome.open, Some(Open::Operations | Open::Loops | Open::Limit)));
            let merged = merge(outcomes.iter().map(|outcome| outcome.check.clone()).collect())?;
            if merged.outcomes.is_empty() {
                return Ok(Err(Compared::Guarded));
            }
            let merged_outcomes = merged.outcomes;
            let is_limited = |outcome: &Outcome| matches!(outcome.open, Some(Open::Limit | Open::NoProgress));
            if outcomes.iter().zip(&merged_outcomes).any(|(plain, merged)| !is_open(&plain) && is_limited(merged)) {
                return Ok(Err(Compared::Limited));
            }
            let is_other_by_design = |plain: &Outcome, merged: &Outcome| {
                let is_made_certain = plain.verdict == Verdict::Possible && merged.verdict == Verdict::Violated;
                plain.verdict != merged.verdict && (is_made_certain || merged.verdict == Verdict::Possible || merged.open == Some(Open::Messages))
            };
            let decided = outcomes
                .iter()
                .zip(&merged_outcomes)
                .filter(|(plain, merged)| !is_open(plain) && !is_other_by_design(plain, merged) && !(is_endless && is_open(merged)));
            let (plain, merged): (Vec<Outcome>, Vec<Outcome>) = decided.map(|(plain, merged)| (plain.clone(), merged.clone())).unzip();
            let verdict = |check: &str| merged_outcomes.iter().find(|outcome| outcome.check == check).map(|outcome| outcome.verdict);
            if verdict("StandardCanFinish") == Some(Verdict::Violated) && verdict("StandardFinishes") == Some(Verdict::Holds) {
                return Ok(Err(Compared::Different(format!("{class}: no run finishes and each run finishes"))));
            }
            if verdicts(&plain) != verdicts(&merged) {
                return Ok(Err(Compared::Different(format!("{class}: {plain:#?} and {merged:#?}"))));
            }
            if plain.iter().any(|outcome| outcome.verdict == Verdict::Error) {
                let without_place = |message: &String| message.lines().filter(|line| !line.starts_with(PLACE_IN_THE_MODULE)).map(String::from).collect();
                let messages =
                    |outcomes: &[Outcome]| -> Vec<Option<Vec<String>>> { outcomes.iter().map(|outcome| outcome.message.as_ref().map(without_place)).collect() };
                return Ok(Err(if messages(&plain) == messages(&merged) {
                    Compared::Refused
                } else {
                    Compared::Different(format!("{class}: {:?} and {:?}", messages(&plain), messages(&merged)))
                }));
            }
            let skipped = outcomes.len() - plain.len();

            Ok(Ok((plain, skipped, is_endless)))
        };
        let compare = |batch_size: usize| -> Result<Compared> {
            let world = world(project, class, batch_size)?;
            let (plain, mut skipped, is_endless) = match compare_verdicts(&world, &directory.join("without-a-cancellation"))? {
                Ok(compared) => compared,
                Err(compared) => return Ok(compared),
            };
            let mut checks = plain.len();
            if Model::convert(project, class, &world)?.handles_cancellation {
                let starts = plain.iter().map(|outcome| outcome.check.clone()).filter(|check| check.starts_with(crate::checks::starts::PREFIX));
                let only_checks = starts.chain([finishes_after_cancel::NAME.into(), crate::checks::cleanup_runs_after_cancel::NAME.into()]).collect();
                let cancelled = ModelOptions { cancellable: true, only_checks: Some(only_checks), ..world.clone() };
                match compare_verdicts(&cancelled, &directory.join("with-a-cancellation"))? {
                    Ok((plain, open, _)) => {
                        checks += plain.len();
                        skipped += open;
                    }
                    Err(compared) => return Ok(compared),
                }
            }
            let limit = if is_endless { EIGHT_TASKS } else { "" };
            let mut states = 0;
            for cancellable in [false, true] {
                let report =
                    both(project, class, &ModelOptions { cancellable, ..world.clone() }, &directory.join(format!("both-{cancellable}")), limit, &|text| text)?;
                match report["status"].as_str() {
                    Some("ok") => states += report["distinct"].as_u64().unwrap_or_default(),
                    _ if is_limit(&report) => return Ok(Compared::Limited),
                    _ => {
                        return Ok(Compared::Different(format!(
                            "{class}, cancellable = {cancellable}: {} {} {}",
                            report["status"], report["name"], report["message"]
                        )));
                    }
                }
            }

            Ok(if is_endless { Compared::Endless { states, checks, skipped } } else { Compared::Same { states, checks, skipped } })
        };

        if world(project, class, AUDIT_BATCH_SIZE).is_err() {
            return Compared::Refused;
        }

        let result = match compare(AUDIT_BATCH_SIZE) {
            Ok(Compared::Limited) => compare(1),
            result => result,
        };

        match result {
            Ok(compared) => compared,
            Err(error) => Compared::Different(format!("{class}: {error}")),
        }
    }

    #[test]
    fn a_label_gives_each_variable_in_any_order() {
        assert_eq!(variable("/\\ batch = <<1>>\n/\\ state = [a |-> 2]", "batch"), "<<1>>");
        assert_eq!(variable("/\\ batch = <<1>>\n/\\ state = [a |-> 2]", "state"), "[a |-> 2]");
        assert_eq!(variable("/\\ state = [a |-> 2]\n/\\ batch = <<1>>", "batch"), "<<1>>");
        assert_eq!(variable("/\\ state = [a |-> 2]\n/\\ batch = <<1>>", "state"), "[a |-> 2]");
    }

    #[test]
    fn both_forms_give_the_same_verdicts_commands_and_final_states() {
        let directory = children::directory("both-forms").unwrap();
        let more = std::env::var("TWA_PROJECTS").unwrap_or_default();
        for path in
            ["tests/php", "tests/php/audit/world", "tests/php/audit/signals", "tests/php/audit/messages", "tests/php/audit/cancelled", "tests/php/audit/rounds"]
                .into_iter()
                .chain(more.split(':').filter(|path| !path.is_empty()))
        {
            let project = Project::open(Path::new(path)).unwrap();
            let classes: Vec<String> = project.workflows().unwrap().into_iter().filter(|(_, (_, error))| error.is_none()).map(|(class, _)| class).collect();
            let only = std::env::var("TWA_CLASSES").unwrap_or_default();
            let classes: Vec<String> = classes.into_iter().filter(|class| only.is_empty() || only.split(':').any(|name| class.ends_with(name))).collect();
            let index = project.index();
            let next = AtomicUsize::new(0);
            let results: Vec<(String, Compared)> = thread::scope(|scope| {
                let work = || {
                    let project = Project::from_index(std::sync::Arc::clone(&index));
                    let mut results = vec![];
                    while let Some(class) = classes.get(next.fetch_add(1, Ordering::Relaxed)) {
                        results.push((class.clone(), compared(&project, class, &directory.join(class.replace('\\', "/")))));
                    }
                    results
                };
                let threads: Vec<_> = (0..WORKERS).map(|_| scope.spawn(work)).collect();
                threads.into_iter().flat_map(|thread| thread.join().unwrap()).collect()
            });
            let names = |matches: &dyn Fn(&Compared) -> bool| -> Vec<&str> {
                results.iter().filter(|(_, result)| matches(result)).map(|(class, _)| class.as_str()).collect()
            };
            let count = |matches: &dyn Fn(&Compared) -> bool| names(matches).len();
            let sums = results.iter().filter_map(|(_, result)| match result {
                Compared::Same { states, checks, skipped } | Compared::Endless { states, checks, skipped } => Some((states, checks, skipped)),
                _ => None,
            });
            let (states, checks, skipped) = sums.fold((0, 0, 0), |sum, more| (sum.0 + more.0, sum.1 + more.1, sum.2 + more.2));
            println!(
                "{path}: {} classes the same, {} the same to 8 tasks, with {checks} checks, {skipped} open checks and {states} states, {} with one error, limited: {:?}, with tokens: {:?}",
                count(&|result| matches!(result, Compared::Same { .. })),
                count(&|result| matches!(result, Compared::Endless { .. })),
                count(&|result| matches!(result, Compared::Refused)),
                names(&|result| matches!(result, Compared::Limited)),
                names(&|result| matches!(result, Compared::Guarded))
            );
            let different: Vec<&String> =
                results.iter().filter_map(|(_, result)| if let Compared::Different(text) = result { Some(text) } else { None }).collect();
            assert_eq!(different, Vec::<&String>::new());
        }
        children::remove(&directory);
    }

    const COMMANDS: &str = "\"The commands differ.\"";
    const CHOICES: &str = "\"The choices differ.\"";

    fn seeded(name: &str, path: &str, class: &str, change: impl Fn(String) -> String) -> Value {
        let project = Project::open(Path::new(path)).unwrap();
        let world = ModelOptions { cancellable: class.starts_with("App\\AfterCancel"), ..world(&project, class, AUDIT_BATCH_SIZE).unwrap() };
        let directory = children::directory(name).unwrap();
        let correct = both(&project, class, &world, &directory.join("correct"), EIGHT_TASKS, &|text| text).unwrap();
        let wrong = both(&project, class, &world, &directory.join("wrong"), EIGHT_TASKS, &change).unwrap();
        children::remove(&directory);
        assert_eq!(correct["status"], "ok", "{name}");

        wrong
    }

    #[test]
    fn comparison_of_both_forms_finds_each_seeded_error() {
        let fixtures = "tests/php";
        let rounds = "tests/php/audit/rounds";
        let seeds = [
            ("dropped-request", rounds, "Example\\Rounds\\Timers", r#"(IF n \in DOMAIN s.requests THEN {<<"promise", s.requests[n]>>} ELSE {})"#, "{}"),
            ("dropped-await", fixtures, "App\\Nexus\\NullHandleWorkflow", r#"{<<"promise", s.awaits[i].promise>>} \cup "#, ""),
            (
                "old-object-numbers",
                fixtures,
                "App\\Compatible\\NewReadyTarget",
                r#"object |-> Ranks(Numbers(kept, "object"))"#,
                r#"object |-> [n \in Numbers(kept, "object") |-> n]"#,
            ),
            ("dropped-child", fixtures, "App\\Compatible\\NewParent", r#"[] operation.kind = "childStart" -> operation"#, "[] FALSE -> operation"),
            ("dropped-nexus-start", fixtures, "App\\Nexus\\AbandonedCallWorkflow", r#"{<<"operation", id + 1>>}"#, "{}"),
            (
                "old-token",
                fixtures,
                "App\\Nexus\\FirstNexusWorkflow",
                "THEN Token(m.operation[CHOOSE",
                "THEN value ELSE IF FALSE THEN Token(m.operation[CHOOSE",
            ),
            ("one-time", rounds, "Example\\Rounds\\Clock", "[value EXCEPT !.time = m.time[@]]", "[value EXCEPT !.time = 1]"),
            ("stopped-clock", rounds, "Example\\Rounds\\Clock", "!.clock = Cardinality(DOMAIN m.time)", "!.clock = 0"),
            ("dropped-handler", fixtures, "App\\Semantics\\RunningHandlerWorkflow", r"Unfinished(s, s.scopes[c]) \/ ", ""),
            ("old-hook", fixtures, "App\\Compatible\\NewCancelOrder", "ELSE m.operation, @)]", r"ELSE [n \in 1..99 |-> n], @)]"),
            ("new-order", rounds, "Example\\Rounds\\Timers", r"Cardinality(numbers \cap (1..n))", r"Cardinality(numbers \cap (n..99))"),
            (
                "dropped-answer",
                fixtures,
                "App\\Branches\\KnownStartWorkflow",
                r"[] name \in OwnAnswers -> CanRead(s.scopes[key[1]], name)",
                r"[] name \in OwnAnswers -> FALSE",
            ),
            ("dropped-lasting-answer", fixtures, "App\\Branches\\KnownAwaitWorkflow", r"name \in Lasting -> TRUE", r"name \in Lasting -> FALSE"),
            ("dropped-shared-answer", fixtures, "App\\Branches\\SignalledOrderWorkflow", r"[] key[1] = 0 -> \E c", r"[] key[1] = 0 -> FALSE /\ \E c"),
            ("dropped-condition-answer", fixtures, "App\\Branches\\AwaitWorkflow", r"[] OTHER -> \E i", r"[] OTHER -> FALSE /\ \E i"),
            ("old-scope-of-an-answer", fixtures, "App\\Branches\\LaterScopeWorkflow", "THEN m.scope[key[1]]", "THEN key[1]"),
            ("old-promise-of-an-answer", fixtures, "App\\Branches\\LaterScopeWorkflow", "ELSE m.promise[key[1]]", "ELSE key[1]"),
            ("old-rounds", fixtures, "App\\Branches\\ForWorkflow", r" /\ name \notin DOMAIN Counters", ""),
            ("old-canceller", fixtures, "App\\Promises\\LateCancelWorkflow", "!.parent = New(m.promise, @)", "!.parent = @"),
            ("dropped-registry", fixtures, "App\\Messages\\PromiseHandlerWorkflow", r" \cup RegistryRefs(s)", ""),
            ("old-registry", fixtures, "App\\Messages\\PromiseHandlerWorkflow", "MovedRegistry(m, s.registry)", "s.registry"),
            ("old-reducer", fixtures, "App\\Promises\\LateReduceWorkflow", r#", "carry", "reducer"} -> Moved(m, value)"#, "} -> Moved(m, value)"),
            ("dropped-final-await", fixtures, "App\\Waits\\DroppedAwaitWorkflow", "THEN FinalAwaits(s) ELSE @", "THEN <<>> ELSE @"),
            ("dropped-cancellation", fixtures, "App\\AfterCancel\\LateRejectionWorkflow", "ELSE DeadError(s, c)", "ELSE Null"),
        ];
        let found: Vec<(&str, String)> = seeds
            .into_iter()
            .map(|(name, path, class, from, to)| {
                let report = seeded(name, path, class, |text| {
                    assert_eq!(text.matches(from).count(), 1, "{name}");
                    text.replace(from, to)
                });

                (
                    name,
                    [&report["name"], &report["message"]]
                        .into_iter()
                        .filter_map(Value::as_str)
                        .map(|text| {
                            let ends = [COMMANDS, CHOICES].into_iter().find(|end| text.ends_with(end));
                            ends.unwrap_or_else(|| text.lines().next().unwrap_or_default())
                        })
                        .collect(),
                )
            })
            .collect();
        let expected = [
            ("dropped-request", "Attempted to apply tuple"),
            ("dropped-await", "Attempted to apply tuple"),
            ("old-object-numbers", "Attempted to apply tuple"),
            ("dropped-child", "Attempted to apply tuple"),
            ("dropped-nexus-start", "SameBatches"),
            ("old-token", "SameBatches"),
            ("one-time", COMMANDS),
            ("stopped-clock", "SameState"),
            ("dropped-handler", "SameFacts"),
            ("old-hook", COMMANDS),
            ("new-order", COMMANDS),
            ("dropped-answer", CHOICES),
            ("dropped-lasting-answer", CHOICES),
            ("dropped-shared-answer", CHOICES),
            ("dropped-condition-answer", CHOICES),
            ("old-scope-of-an-answer", "SameState"),
            ("old-promise-of-an-answer", "SameState"),
            ("old-rounds", "SameState"),
            ("old-canceller", COMMANDS),
            ("dropped-registry", "Attempted to apply function:"),
            ("old-registry", "SameState"),
            ("old-reducer", "SameState"),
            ("dropped-final-await", "SameFacts"),
            ("dropped-cancellation", "SameFacts"),
        ];
        assert_eq!(found, expected.map(|(name, finding)| (name, finding.to_string())));
    }
}
