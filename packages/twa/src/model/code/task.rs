use super::{StepId, TaskId};
use crate::model::tree::{ScopeId, ScopeKind};

pub const MAIN: TaskId = 0;

#[derive(Debug)]
pub struct Task {
    pub kind: TaskKind,
    pub root: TaskId,
    pub entry: StepId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
    Main,
    Handler {
        handler: usize,
        message: usize,
    },
    Scope {
        scope: ScopeId,
        parent: TaskId,
        kind: ScopeKind,
    },
}

impl Task {
    pub fn is_handler(&self) -> bool {
        matches!(self.kind, TaskKind::Handler { .. })
    }

    pub fn is_root(&self) -> bool {
        !matches!(self.kind, TaskKind::Scope { .. })
    }

    pub fn is_detached(&self) -> bool {
        match self.kind {
            TaskKind::Main | TaskKind::Handler { .. } => true,
            TaskKind::Scope { kind, .. } => kind == ScopeKind::Detached,
        }
    }

    pub fn is_reaction(&self) -> bool {
        matches!(
            self.kind,
            TaskKind::Scope {
                kind: ScopeKind::Reaction,
                ..
            }
        )
    }

    pub fn is_scope(&self, scope: ScopeId) -> bool {
        matches!(self.kind, TaskKind::Scope { scope: own, .. } if own == scope)
    }
}
