use super::events::{Events, described};
use crate::model::code::{Act, StepId, TaskId};
use crate::model::question::Question;
use crate::model::run::State;
use std::collections::BTreeSet;

impl Events<'_> {
    pub fn add_finding(&mut self, question: Question, last: &State) {
        self.go_on_after_a_scope(last);
        match question {
            Question::LostOperation => self.add_lost_operations(last),
            Question::RunningHandler => self.add_running_handlers(last),
            Question::CancelledCleanup => self.add_cancelled_cleanup(last),
        }
    }

    fn add_lost_operations(&mut self, last: &State) {
        let table = self.table;
        let mut starts = BTreeSet::new();
        for (index, used) in table.operations.uses.iter().enumerate() {
            let is_awaited = (0..last.at.len()).any(|task| {
                let waited = table
                    .operations
                    .waited_by(table.code, self.step(task, last));
                waited.contains(&(index + 1)) && self.is_wanted(task, last)
            });
            if used.matters && last.open[index] > 0 && !last.seen[index] && !is_awaited {
                starts.extend(self.last_start(used.operation));
            }
        }
        for start in starts {
            let (operation, place) = self.started[start];
            self.push(place, format!("nobody waits for {}", self.name(operation)));
        }
    }

    fn add_running_handlers(&mut self, last: &State) {
        for task in 0..last.at.len() {
            let step = self.step(task, last);
            let code = self.table.code;
            if code.tasks[task].is_handler()
                && !self.table.is_abandoned(task)
                && !matches!(code.steps[step].act, Act::Idle | Act::End(_))
                && !self.can_be_over(task, last)
                && let Some(handler) = self.handler(task)
            {
                let event = format!("the {} still runs", described(handler));
                self.push(code.steps[step].place, event);
            }
        }
    }

    fn add_cancelled_cleanup(&mut self, last: &State) {
        let task = last.turn - 1;
        let step = &self.table.code.steps[self.step(task, last)];
        if let Act::Start { operation, .. } = step.act {
            self.refuse(step.place, operation);
        }
    }

    fn is_wanted(&self, task: TaskId, last: &State) -> bool {
        let code = self.table.code;
        let mut others = 0..last.at.len();
        !code.tasks[task].is_reaction()
            || others.any(|other| {
                let step = self.step(other, last);
                matches!(code.steps[step].act, Act::Join(scope)
                    if self.table.task_of(step, scope) == Some(task))
                    && self.is_wanted(other, last)
            })
    }

    fn can_be_over(&self, task: TaskId, last: &State) -> bool {
        let step = self.step(task, last);
        let can_end = self.table.can_end_without_a_wait(step);
        match self.table.code.steps[step].act {
            Act::Until { .. } | Act::WaitForUnknown => can_end,
            Act::Join(scope) => {
                let scope = self.table.task_of(step, scope);
                can_end && scope.is_some_and(|scope| self.can_be_over(scope, last))
            }
            _ => false,
        }
    }

    fn step(&self, task: TaskId, state: &State) -> StepId {
        self.table.step_of(state.at[task])
    }
}
