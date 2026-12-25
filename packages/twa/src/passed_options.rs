use crate::ast::Expr;
use crate::types::Environment;
use crate::types::StubOptions;
use crate::types::Type;
use crate::types::Types;
use crate::types::syntax::is_unchanged;
use std::rc::Rc;

impl Types<'_> {
    pub fn with_passed_options(&self, passed: Type, value: &Expr, caller: &Rc<Environment>) -> Type {
        let is_options = passed.class.as_deref().is_some_and(|class| class.starts_with("Temporal\\") && class.ends_with("Options"));
        match self.stub_options(Some(value), caller) {
            Ok(options) if is_options => Type { options: StubOptions { is_built: true, ..options }, ..passed },
            _ => passed,
        }
    }

    pub fn passed_options(&self, name: &str, environment: &Environment) -> Option<StubOptions> {
        let passed = environment.parameters.get(name).filter(|passed| passed.options.is_built && is_unchanged(&environment.function, name))?;

        Some(StubOptions { is_built: false, ..passed.options.clone() })
    }
}
