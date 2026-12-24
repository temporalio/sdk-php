use super::{Compiler, NULL, PHP_ERROR};
use crate::ast::At;
use crate::error::Result;
use crate::misuse::BAD_METHOD_CALL;
use crate::project::{attribute, short_name};
use crate::routine::Frame;
use crate::tla;

impl Compiler<'_> {
    pub(crate) fn misuse(&mut self, class: &str, message: &str, frame: &Frame, at: &At) -> Result<String> {
        let error = self.report_misuse(class, message, at)?;
        self.throw(error, frame, at)?;

        Ok(NULL.into())
    }

    pub(super) fn report_misuse(&mut self, class: &str, message: &str, at: &At) -> Result<String> {
        self.locate_misuse(class, message, at);
        let error = format!("Throwable({}, {}, Null)", self.throwable(class)?, tla::string(message));
        self.step(&format!("[{} EXCEPT !.phpError = IF @ = Null THEN {error} ELSE @]", self.state()), at)?;

        Ok(error)
    }

    pub(crate) fn bad_call_message(&mut self, message: &str, at: &At) -> Result<String> {
        self.throwable(BAD_METHOD_CALL)?;
        self.locate_misuse(BAD_METHOD_CALL, message, at);

        Ok(tla::string(message))
    }

    pub(super) fn receiver_kind(&self, class: &str) -> Result<Option<&'static str>> {
        let lineage = self.project.lineage(class)?;
        let receivers = [
            ("Temporal\\Activity\\ActivityInterface", "activity"),
            ("Temporal\\Activity\\LocalActivityInterface", "activity"),
            ("Temporal\\Workflow\\WorkflowInterface", "called workflow"),
        ];

        Ok(receivers.into_iter().find(|(name, _)| attribute(lineage.iter().map(|class| &class.attributes), name).is_some()).map(|(_, receiver)| receiver))
    }

    fn locate_misuse(&mut self, class: &str, message: &str, at: &At) {
        self.locate(PHP_ERROR, &format!("{}: {message}", short_name(class)), at);
    }
}
