mod answer;
mod module;
mod run;
mod time;
mod together;
mod ways;

pub use answer::{Answer, Reason};
pub use time::Time;
pub use ways::Way;

use crate::checks::{Check, Kind, conditions};
use crate::files;
use crate::model::Model;
use crate::reduction::{NONE, reduction};
use module::{FILE, TOGETHER};
use run::{Event, Graph, Run};
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Instant;
use together::Together;

const TIMES_FOR_A_TRACE: u64 = 4;

#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub megabytes: u64,
    pub reduced_states: usize,
}

pub struct Search<'a> {
    checker: &'a Path,
    folder: PathBuf,
    budget: Budget,
    time: &'a Time,
    together: OnceCell<Together>,
    decisive: Vec<String>,
}

impl<'a> Search<'a> {
    pub fn new(checker: &'a Path, folder: &Path, model: &Model, budget: Budget, time: &'a Time) -> Result<Self> {
        let facts: Vec<_> = model.checks.iter().filter_map(|check| check.reads.clone()).collect();
        let certain: Vec<_> = model.checks.iter().map(Check::without_assumptions).collect();
        let conditions: Vec<_> = conditions().collect();
        let all: Vec<_> = model.checks.iter().chain(&certain).chain(&conditions).collect();
        let together: Vec<_> = all.iter().copied().filter(|check| check.kind != Kind::Ends).collect();
        let decisive = if all.len() == together.len() { certain.iter().map(|check| check.definition().into()).collect() } else { vec![] };
        for (graph, reduction) in [(Graph::Full, NONE), (Graph::Reduced, &reduction(&facts))] {
            let folder = folder.join(graph.name());
            files::write(&folder, &model.text, reduction)?;
            fs::write(folder.join("Search.tla"), module::module(budget.reduced_states, &certain, &together))?;
            fs::write(folder.join(config(TOGETHER)), module::together(graph))?;
            for check in &all {
                fs::write(folder.join(config(check.definition())), module::config(check, graph))?;
            }
        }

        Ok(Self { checker, folder: folder.into(), budget, time, together: OnceCell::new(), decisive })
    }

    pub fn finds(&self, check: &Check) -> Result<bool> {
        Ok(self.together()?.found.contains_key(check.definition()))
    }

    pub fn is_complete(&self) -> Result<bool> {
        Ok(self.together()?.rest == Answer::Absent)
    }

    pub fn answer(&self, check: &Check) -> Result<Answer> {
        let config = config(check.definition());
        if check.kind == Kind::Ends {
            return Ok(self.search((FILE, &config), self.time.seconds_of_a_search())?.1);
        }
        let together = self.together()?;

        match together.found.get(check.definition()) {
            Some(seconds) => Ok(self.search((FILE, &config), self.time.seconds_of_a_search().max(TIMES_FOR_A_TRACE * (seconds + 1)))?.1),
            None => Ok(together.rest.clone()),
        }
    }

    fn together(&self) -> Result<&Together> {
        if self.together.get().is_none() {
            let (found, rest) = self.search((FILE, &config(TOGETHER)), self.time.seconds_of_a_search())?;
            _ = self.together.set(Together { found, rest });
        }

        Ok(self.together.get().expect("the answers of the search"))
    }

    fn is_decided_by(&self, found: &BTreeMap<String, u64>) -> bool {
        !self.decisive.is_empty() && self.decisive.iter().all(|check| found.contains_key(check))
    }

    fn search(&self, question: (&str, &str), seconds: u64) -> Result<(BTreeMap<String, u64>, Answer)> {
        let mut found = BTreeMap::new();
        if self.time.left().is_zero() {
            return Ok((found, Answer::Unknown(Reason::Class)));
        }
        let started = Instant::now();
        let (sender, events) = channel();
        let half = (seconds.div_ceil(2), self.budget.megabytes.div_ceil(2));
        let start = |graph| Run::start(self.checker, &self.folder, graph, question, half, sender.clone());
        let mut full = start(Graph::Full)?;
        let mut reduced = None;
        let mut is_full_over = false;
        let mut last = None;
        while !is_full_over || last.is_none() {
            let Ok(event) = events.recv_timeout(self.time.left()) else { return Ok((found, Answer::Unknown(Reason::Class))) };
            match event {
                Event::Large => {}
                Event::Found(name) => {
                    found.entry(name).or_insert_with(|| started.elapsed().as_secs());
                    if self.is_decided_by(&found) {
                        return Ok((found, Answer::Unknown(Reason::States)));
                    }
                    continue;
                }
                Event::End { graph, report, bounds } => {
                    let run = if graph == Graph::Full { &mut full } else { reduced.as_mut().expect("a started search") };
                    let answer = run.answer(report, bounds)?;
                    if answer.is_decided() {
                        return Ok((found, answer));
                    }
                    match graph {
                        Graph::Full => is_full_over = true,
                        Graph::Reduced => last = Some(answer),
                    }
                }
            }
            if reduced.is_none() {
                reduced = Some(start(Graph::Reduced)?);
            }
        }

        Ok((found, last.expect("an answer of the reduced graph")))
    }
}

fn config(name: &str) -> String {
    format!("{name}.cfg")
}
