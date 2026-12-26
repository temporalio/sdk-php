use super::{StepId, TaskId};
use crate::model::tree::{ErrorKind, Try};

pub type FrameId = usize;
pub type GuardId = usize;
pub type CopyId = usize;

#[derive(Clone, Copy)]
pub struct Inside {
    pub task: TaskId,
    pub frame: Option<FrameId>,
    pub copy: CopyId,
    pub caught: ErrorKind,
    pub is_cleanup: bool,
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub kind: FrameKind,
    pub outside: Inside,
}

#[derive(Clone, Copy)]
pub enum FrameKind {
    Loop { again: StepId, after: StepId },
    TryBody(GuardId),
    CatchBody(GuardId),
}

#[derive(Clone, Copy)]
pub struct Guard<'w> {
    pub node: &'w Try,
    pub after: StepId,
    pub outside: Inside,
}

impl Frame {
    pub fn guard(&self) -> Option<GuardId> {
        match self.kind {
            FrameKind::Loop { .. } => None,
            FrameKind::TryBody(guard) | FrameKind::CatchBody(guard) => Some(guard),
        }
    }
}
