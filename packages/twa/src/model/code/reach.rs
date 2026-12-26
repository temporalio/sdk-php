use super::{Act, Code, StepId};
use std::collections::BTreeSet;

impl Code<'_> {
    pub fn reachable(&self) -> BTreeSet<StepId> {
        let entries = self.tasks.iter().filter(|task| task.is_root());
        self.reachable_from(entries.map(|task| task.entry).collect(), |_| false)
    }

    pub fn can_run_again(&self, step: StepId) -> bool {
        let after = self.reachable_from(self.next_steps(step), |_| false);
        after.contains(&step)
    }

    pub fn reachable_from(
        &self,
        from: Vec<StepId>,
        is_border: impl Fn(StepId) -> bool,
    ) -> BTreeSet<StepId> {
        let mut left = from;
        let mut reached = BTreeSet::new();
        while let Some(step) = left.pop() {
            if !is_border(step) && reached.insert(step) {
                left.extend(self.next_steps(step));
            }
        }
        reached
    }

    pub fn next_steps(&self, step: StepId) -> Vec<StepId> {
        let forked = match self.steps[step].act {
            Act::Fork(scope) => self.task_of(self.root_of(step), scope),
            _ => None,
        };
        let entry = forked.map(|task| self.tasks[task].entry);
        self.steps[step].targets().chain(entry).collect()
    }
}
