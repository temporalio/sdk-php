use crate::model::code::{Act, Code, StepId, TaskId};
use crate::model::tree::{ErrorKind, Mode, Operation, OperationId};
use std::collections::BTreeSet;

pub struct Operations {
    pub uses: Vec<Use>,
}

pub struct Use {
    pub root: TaskId,
    pub operation: OperationId,
    pub tasks: BTreeSet<TaskId>,
    pub matters: bool,
    pub is_waited: bool,
    pub is_raced: bool,
    pub error: Option<ErrorKind>,
}

impl Operations {
    pub fn of(code: &Code, reached: &BTreeSet<StepId>) -> Self {
        let mut all = Self { uses: vec![] };
        for step in reached {
            if let Act::Start { operation, .. } = code.steps[*step].act {
                all.add(code, *step, operation);
            }
        }
        for step in reached {
            if let Act::Wait(mode, operations) = &code.steps[*step].act {
                for number in all.numbers(code.root_of(*step), operations) {
                    let found = &mut all.uses[number - 1];
                    found.is_waited = true;
                    found.is_raced |= *mode != Mode::All;
                }
            }
        }
        all.uses.retain(|found| found.matters || found.is_waited);
        all
    }

    fn add(&mut self, code: &Code, step: StepId, operation: OperationId) {
        let root = code.root_of(step);
        let task = code.steps[step].task;
        let Operation { kind, error, .. } = code.workflow.operations[operation.0];
        let mut uses = self.uses.iter_mut();
        match uses.find(|found| found.root == root && found.operation == operation) {
            Some(found) => {
                found.tasks.insert(task);
            }
            None => self.uses.push(Use {
                root,
                operation,
                tasks: BTreeSet::from([task]),
                matters: kind.is_lost_at_the_end(),
                error: kind.can_fail().then_some(ErrorKind::Error(error)),
                is_waited: false,
                is_raced: false,
            }),
        }
    }

    pub fn number(&self, root: TaskId, operation: OperationId) -> Option<usize> {
        let is_same = |found: &Use| found.root == root && found.operation == operation;
        self.uses.iter().position(is_same).map(|index| index + 1)
    }

    pub fn numbers(&self, root: TaskId, operations: &[OperationId]) -> BTreeSet<usize> {
        let all = |operation: OperationId| {
            let uses = self.uses.iter().enumerate();
            let uses = uses.filter(move |(_, found)| found.operation == operation);
            uses.map(|(index, _)| index + 1)
        };
        let numbers = operations
            .iter()
            .flat_map(|operation| match self.number(root, *operation) {
                Some(number) => vec![number],
                None => all(*operation).collect(),
            });
        numbers.collect()
    }

    pub fn started_by(&self, task: TaskId) -> BTreeSet<usize> {
        let uses = self.uses.iter().enumerate();
        let uses = uses.filter(|(_, found)| found.tasks.contains(&task));
        uses.map(|(index, _)| index + 1).collect()
    }

    pub fn waited_again(
        &self,
        code: &Code,
        reached: &BTreeSet<StepId>,
        wait: StepId,
    ) -> BTreeSet<usize> {
        let waited = self.waited_by(code, wait);
        let is_again = |number: &usize| {
            let is_wait = |step: &StepId| self.waited_by(code, *step).contains(number);
            let task = code.steps[wait].task;
            let mut others = reached
                .iter()
                .filter(|step| code.steps[**step].task != task);
            let is_start = |step: StepId| match code.steps[step].act {
                Act::Start { operation, .. } => {
                    self.number(code.root_of(step), operation) == Some(*number)
                }
                _ => false,
            };
            let after = code.reachable_from(code.next_steps(wait), is_start);
            others.any(is_wait) || after.iter().any(is_wait)
        };
        waited.iter().copied().filter(is_again).collect()
    }

    pub fn waited_by(&self, code: &Code, step: StepId) -> BTreeSet<usize> {
        match &code.steps[step].act {
            Act::Wait(_, operations) => self.numbers(code.root_of(step), operations),
            _ => BTreeSet::new(),
        }
    }
}
