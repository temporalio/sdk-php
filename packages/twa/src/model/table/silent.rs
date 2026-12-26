use super::Table;
use super::memory::Memory;
use crate::model::code::{Act, Ending, StepId, TaskId, end};
use std::collections::{BTreeSet, VecDeque};

impl Table<'_> {
    pub fn remember(&mut self) {
        let choices = self.reached.iter().copied();
        let choices = choices.filter(|step| matches!(self.code.steps[*step].act, Act::Choose(_)));
        self.idle_choices = choices.collect();
        loop {
            self.memory = Memory::of(self.code, &self.reached, &self.idle_choices);
            let choices = self.idle_choices.iter().copied();
            let busy = choices.filter(|step| self.has_two_ends(*step));
            let busy: Vec<_> = busy.collect();
            if busy.is_empty() {
                return;
            }
            self.idle_choices.retain(|step| !busy.contains(step));
        }
    }

    fn has_two_ends(&self, choice: StepId) -> bool {
        let task = self.code.steps[choice].task;
        self.visible_from(task, choice).len() > 1
    }

    pub fn visible_from(&self, task: TaskId, step: StepId) -> BTreeSet<StepId> {
        let mut left = vec![step];
        let mut passed = BTreeSet::new();
        let mut visible = BTreeSet::new();
        while let Some(step) = left.pop() {
            if !self.is_silent(step) {
                visible.insert(self.settled(task, step));
            } else if passed.insert(step) {
                left.extend(&self.code.steps[step].to);
            }
        }
        visible
    }

    pub fn silent_way(&self, task: TaskId, from: &[StepId], to: StepId) -> Vec<StepId> {
        let mut ways: VecDeque<_> = from.iter().map(|step| vec![*step]).collect();
        let mut passed = BTreeSet::new();
        while let Some(mut way) = ways.pop_front() {
            let last = way[way.len() - 1];
            if !self.is_silent(last) {
                if self.settled(task, last) == to {
                    way.pop();
                    return way;
                }
            } else if passed.insert(last) {
                let next = self.code.steps[last].to.iter();
                ways.extend(next.map(|step| [way.as_slice(), &[*step]].concat()));
            }
        }
        vec![]
    }

    fn settled(&self, task: TaskId, step: StepId) -> StepId {
        match self.code.steps[step].act {
            Act::End(_) if !self.joined.contains(&task) => end(Ending::Completed),
            _ => step,
        }
    }

    fn is_silent(&self, step: StepId) -> bool {
        match &self.code.steps[step].act {
            Act::Pass | Act::Return | Act::Throw | Act::ContinueAsNew => true,
            Act::Choose(_) if self.idle_choices.contains(&step) => true,
            Act::Choose(condition) => {
                self.memory.condition(&condition.key).is_none()
                    && self.memory.names(&condition.names).is_empty()
            }
            Act::Write(names) | Act::Learn(names) => {
                self.memory.names(names).is_empty() && self.memory.opened_by(step).is_empty()
            }
            Act::Look(scope) | Act::Join(scope) => self.task_of(step, *scope).is_none(),
            Act::Cancel(scope) => {
                let task = self.task_of(step, *scope);
                task.is_none_or(|task| self.code.tasks[task].is_detached())
            }
            _ => false,
        }
    }
}
