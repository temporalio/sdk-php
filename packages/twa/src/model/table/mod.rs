mod memory;
mod operations;
mod silent;
mod text;
mod value;

pub use text::{MODULE, configuration, module};

use super::code::{Act, Code, Ending, IDLE, MAIN, StepId, TaskId, end};
use super::tree::{ErrorKind, ScopeId};
use memory::Memory;
use operations::Operations;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Certainty {
    Possible,
    Certain,
}

pub struct Table<'c> {
    pub code: &'c Code<'c>,
    pub rows: Vec<Row>,
    pub entries: Vec<BTreeSet<usize>>,
    pub operations: Operations,
    certainty: Certainty,
    memory: Memory,
    reached: BTreeSet<StepId>,
    joined: BTreeSet<TaskId>,
    numbers: BTreeMap<StepId, usize>,
}

pub struct Row {
    pub step: StepId,
    ways: Vec<BTreeSet<usize>>,
    raises: BTreeMap<ErrorKind, BTreeSet<usize>>,
}

impl<'c> Table<'c> {
    pub fn of(code: &'c Code<'c>, certainty: Certainty) -> Self {
        let reached = code.reachable();
        let memory = match certainty {
            Certainty::Possible => Memory::default(),
            Certainty::Certain => Memory::of(code, &reached),
        };
        let mut table = Self {
            code,
            rows: vec![],
            entries: vec![],
            operations: Operations::of(code, &reached),
            certainty,
            memory,
            joined: joined(code, &reached),
            reached,
            numbers: BTreeMap::new(),
        };
        table.fill();
        table
    }

    fn fill(&mut self) {
        self.number(IDLE);
        let main_ends = [ErrorKind::Failure, ErrorKind::Cancel, ErrorKind::Own].map(Ending::Raised);
        for ending in [Ending::Completed].into_iter().chain(main_ends) {
            self.number(end(ending));
        }
        for task in 0..self.code.tasks.len() {
            let entries = self.targets(task, self.code.tasks[task].entry);
            self.entries.push(entries);
        }
        let mut filled = 0;
        while filled < self.rows.len() {
            let code = self.code;
            let step = &code.steps[self.rows[filled].step];
            let ways = step.to.iter().map(|to| self.targets(step.task, *to));
            self.rows[filled].ways = ways.collect();
            let raises = step.raises.iter();
            let raises = raises.map(|(kind, to)| (*kind, self.targets(step.task, *to)));
            self.rows[filled].raises = raises.collect();
            filled += 1;
        }
    }

    fn targets(&mut self, task: TaskId, step: StepId) -> BTreeSet<usize> {
        let steps = self.visible_from(task, step);
        steps.into_iter().map(|step| self.number(step)).collect()
    }

    fn number(&mut self, step: StepId) -> usize {
        if let Some(number) = self.numbers.get(&step) {
            return *number;
        }
        self.rows.push(Row {
            step,
            ways: vec![],
            raises: BTreeMap::new(),
        });
        self.numbers.insert(step, self.rows.len());
        self.rows.len()
    }

    pub fn task_of(&self, step: StepId, scope: ScopeId) -> Option<TaskId> {
        self.code.task_of(self.code.root_of(step), scope)
    }

    pub fn step_of(&self, row: usize) -> StepId {
        self.rows[row - 1].step
    }
}

fn joined(code: &Code, reached: &BTreeSet<StepId>) -> BTreeSet<TaskId> {
    let joins = reached
        .iter()
        .filter_map(|step| match code.steps[*step].act {
            Act::Join(scope) => code.task_of(code.root_of(*step), scope),
            _ => None,
        });
    joins.chain([MAIN]).collect()
}
