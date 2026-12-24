use super::{Compiler, place};
use crate::ast::Expr;
use crate::error::{CANNOT_CHECK, Error};

impl<'a> Compiler<'a> {
    pub(super) fn assume_first_run(&mut self, call: &Expr) {
        if self.log_guards.contains(&std::ptr::from_ref(call)) {
            return;
        }
        let at = &call.at;
        self.assume(format!(
            "The model takes Workflow::isReplaying() in {} as false. The check does not see a replay. A branch on this value can break a replay.",
            place(at)
        ));
        let reason = "Unsupported Workflow::isReplaying() that is not only for the logger, in a comparison with a replay";
        self.replay_errors.push(Error::refused(at, reason, &CANNOT_CHECK));
    }
}
