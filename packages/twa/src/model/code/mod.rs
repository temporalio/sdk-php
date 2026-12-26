mod exits;
mod inside;
mod jumps;
mod reach;
mod step;
mod task;
mod writer;

pub use step::{Act, Ending, Step, StepId, TaskId};
pub use task::{MAIN, Task, TaskKind};
pub use writer::{IDLE, end};

use crate::model::tree::{ErrorId, ErrorKind, HandlerKind, ScopeId, Workflow};
use writer::Writer;

pub struct Code<'w> {
    pub workflow: &'w Workflow,
    pub steps: Vec<Step>,
    pub tasks: Vec<Task>,
}

impl<'w> Code<'w> {
    pub fn of(workflow: &'w Workflow) -> Self {
        Writer::new(workflow).write_all()
    }

    pub fn kinds(&self) -> impl Iterator<Item = ErrorKind> + use<> {
        let errors = (0..self.workflow.errors).map(|error| ErrorKind::Error(ErrorId(error)));
        [ErrorKind::Cancel].into_iter().chain(errors)
    }

    pub fn endings(&self) -> impl Iterator<Item = Ending> + use<> {
        let raised = self.kinds().map(Ending::Raised);
        [Ending::Completed].into_iter().chain(raised)
    }

    pub fn root_of(&self, step: StepId) -> TaskId {
        self.tasks[self.steps[step].task].root
    }

    pub fn is_of_signal(&self, task: TaskId) -> bool {
        match self.tasks[self.tasks[task].root].kind {
            TaskKind::Handler { handler, .. } => {
                self.workflow.handlers[handler].kind == HandlerKind::Signal
            }
            _ => false,
        }
    }

    pub fn task_of(&self, root: TaskId, scope: ScopeId) -> Option<TaskId> {
        let mut tasks = (0..self.tasks.len()).filter(|task| self.tasks[*task].is_scope(scope));
        let first = tasks.clone().next();
        tasks.find(|task| self.tasks[*task].root == root).or(first)
    }
}
