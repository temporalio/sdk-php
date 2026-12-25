use twa_ir::engine::ContextId;
use twa_ir::graph::{Line, Name};

pub struct Found {
    pub context: ContextId,
    pub line: Line,
    pub construct: String,
    pub reason: &'static str,
    pub message: &'static str,
    pub is_of_process: bool,
    pub unknown: Option<Name>,
}

impl Found {
    pub fn new(context: ContextId, line: Line, construct: String, reason: &'static str, message: &'static str) -> Self {
        Self { context, line, construct, reason, message, is_of_process: false, unknown: None }
    }
}
