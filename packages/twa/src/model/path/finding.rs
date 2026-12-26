use super::events::Events;
use crate::model::code::{Act, StepId, TaskId};
use crate::model::question::Question;
use crate::model::run::State;
use std::collections::BTreeSet;

impl Events<'_> {
    pub fn add_finding(&mut self, question: Question, last: &State) {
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
            let is_awaited = last.at.iter().any(|row| {
                let waited = table.operations.waited_by(table.code, table.step_of(*row));
                waited.contains(&(index + 1))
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
                && !matches!(code.steps[step].act, Act::Idle | Act::End(_))
                && let Some(handler) = self.handler(task)
            {
                let event = format!("the handler `{}` still runs", handler.name);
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

    fn step(&self, task: TaskId, state: &State) -> StepId {
        self.table.step_of(state.at[task])
    }
}
