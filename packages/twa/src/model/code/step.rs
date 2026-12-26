use crate::model::tree::{Condition, ErrorKind, Mode, OperationId, Place, ScopeId};
use std::collections::BTreeMap;

pub type StepId = usize;
pub type TaskId = usize;

#[derive(Debug)]
pub struct Step {
    pub task: TaskId,
    pub place: Place,
    pub act: Act,
    pub to: Vec<StepId>,
    pub raises: BTreeMap<ErrorKind, StepId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ending {
    Completed,
    Raised(ErrorKind),
}

#[derive(Debug)]
pub enum Act {
    Idle,
    End(Ending),
    Finish(Ending),
    Pass,
    Return,
    Throw,
    ContinueAsNew,
    Choose(Condition),
    Write(Vec<String>),
    Learn(Vec<String>),
    Start {
        operation: OperationId,
        is_cleanup: bool,
    },
    Wait(Mode, Vec<OperationId>),
    Until {
        names: Vec<String>,
        timer: Option<OperationId>,
    },
    WaitForUnknown,
    WaitForHandlers,
    Fork(ScopeId),
    Look(ScopeId),
    Join(ScopeId),
    Cancel(ScopeId),
}

impl Step {
    pub fn targets(&self) -> impl Iterator<Item = StepId> {
        self.to.iter().chain(self.raises.values()).copied()
    }
}
