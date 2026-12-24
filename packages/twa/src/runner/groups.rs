use super::{Assertion, RuleFile};
use crate::cache;
use crate::error::{Error, Result, caught};
use crate::model::{Cases, MEMORY, Outcome, cores, units};
use crate::options::ModelOptions;
use crate::project::Project;
use crate::rules::Verdict;
use crate::run::{PATHS, run};
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

pub(super) struct Group {
    pub(super) class: String,
    pub(super) world: Map<String, Value>,
    pub(super) rules: Map<String, Value>,
    pub(super) standard: Option<Value>,
    pub(super) members: Vec<(usize, usize)>,
}

impl Group {
    pub(super) fn options(&self) -> Value {
        let mut options = self.world.clone();
        if !self.rules.is_empty() {
            options.insert("rules".into(), self.rules.clone().into());
        }
        if let Some(standard) = &self.standard {
            options.insert("standard".into(), standard.clone());
        }
        options.into()
    }

    pub(super) fn outcomes(&self, outcomes: &[Outcome], assertion: &Assertion) -> std::result::Result<Vec<Outcome>, String> {
        let rule = assertion.options["rules"].as_object().and_then(|rules| rules.keys().next());
        let selected: Vec<Outcome> = outcomes
            .iter()
            .filter(|outcome| match rule {
                Some(rule) => outcome.rule == *rule,
                None => !self.rules.contains_key(&outcome.rule),
            })
            .filter(|outcome| outcome.check.starts_with(assertion.checks))
            .cloned()
            .collect();
        match selected.iter().find(|outcome| outcome.verdict == Verdict::Error) {
            Some(outcome) => Err(outcome.message.clone().unwrap_or_default()),
            None => Ok(selected),
        }
    }
}

pub(super) fn grouped(files: &[RuleFile], members: impl IntoIterator<Item = (usize, usize)>, single: bool) -> Vec<Group> {
    let mut groups: Vec<Group> = vec![];
    for (file, index) in members {
        let assertion = &files[file].assertions[index];
        let mut world = assertion.options.as_object().cloned().unwrap_or_default();
        let rules = world.remove("rules").and_then(|rules| rules.as_object().cloned()).unwrap_or_default();
        let standard = world.remove("standard");
        let fits = |group: &Group| {
            !single
                && group.class == assertion.class
                && group.world == world
                && rules.keys().all(|name| !group.rules.contains_key(name))
                && (standard.is_none() || group.standard.is_none() || group.standard == standard)
        };
        match groups.iter_mut().find(|group| fits(group)) {
            Some(group) => {
                group.rules.extend(rules);
                group.standard = group.standard.take().or(standard);
                group.members.push((file, index));
            }
            None => groups.push(Group { class: assertion.class.clone(), world, rules, standard, members: vec![(file, index)] }),
        }
    }

    groups
}

pub(super) fn evaluate(
    project: &Project,
    groups: &[Group],
    output: &Path,
    first: usize,
    engine: bool,
    seconds: Option<u64>,
    memory: Option<u32>,
) -> Vec<Result<Vec<Outcome>>> {
    let mut results: Vec<Option<Result<Vec<Outcome>>>> = groups.iter().map(|_| None).collect();
    let mut parsed = vec![];
    for (index, group) in groups.iter().enumerate() {
        match serde_json::from_value::<ModelOptions>(group.options()) {
            Ok(options) => parsed.push((index, group, ModelOptions { cache: Some(output.join(cache::DIRECTORY)), seconds, memory, ..options })),
            Err(error) => results[index] = Some(Err(Error::Project(error.to_string()))),
        }
    }
    let memory = parsed.iter().map(|(_, _, options)| options.memory.unwrap_or(MEMORY)).min().unwrap_or(MEMORY);
    let units = units(memory, parsed.len());
    let mut jobs = vec![];
    for (index, group, mut options) in parsed {
        options.parallel_checks = u32::try_from(units).unwrap_or(u32::MAX);
        match Cases::convert(project, &group.class, &options) {
            Ok(cases) => jobs.push((index, cases)),
            Err(Error::Unsupported { .. }) if engine => results[index] = Some(run(project, &group.class, &options, PATHS)),
            Err(error) => results[index] = Some(Err(error)),
        }
    }
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        let threads: Vec<_> = (0..units.min(cores()))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = vec![];
                    while let Some((index, cases)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        done.push((*index, caught(|| cases.check(&output.join((first + index).to_string())))));
                    }
                    done
                })
            })
            .collect();
        for (index, result) in threads.into_iter().flat_map(|thread| thread.join().unwrap_or_default()) {
            results[index] = Some(result);
        }
    });

    results.into_iter().map(|result| result.unwrap_or_else(|| Err(Error::Project("The check did not run.".into())))).collect()
}
