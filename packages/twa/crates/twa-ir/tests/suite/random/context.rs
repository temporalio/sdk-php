use super::interpret::Interpreter;
use super::snapshots::{Frame, Wrong};
use twa_ir::engine::ContextId;
use twa_ir::graph::FunctionId;

impl Interpreter<'_> {
    pub fn check(&self, contexts: &mut Vec<ContextId>, function: FunctionId, (block, step): (usize, usize), frame: &Frame) {
        let mut last = String::new();
        contexts.retain(|context| match self.snapshots.check(*context, block, step, frame, &self.things, self.program) {
            Ok(()) => true,
            Err(Wrong::Origin(reason)) => {
                last = reason;

                false
            }
            Err(Wrong::Value(reason)) => {
                panic!("{context:?} {function:?} block {block} step {step}: {reason}\nframe {frame:?}\nthings {:?}", self.things)
            }
        });
        assert!(!contexts.is_empty(), "{function:?} block {block} step {step}: {last}\nframe {frame:?}\nthings {:?}", self.things);
    }
}
