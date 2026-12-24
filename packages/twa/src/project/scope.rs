use super::Project;
use super::parents::extends_itself;
use crate::ast::{ClassKind, Function};
use crate::error::Result;
use std::rc::Rc;

impl Project {
    pub fn scope(&self, class: &str, function: &Rc<Function>) -> Result<String> {
        Ok(self.declaring(class, function)?.unwrap_or_else(|| class.into()))
    }

    pub(super) fn declaring(&self, class: &str, function: &Rc<Function>) -> Result<Option<String>> {
        let Some(found) = self.find(class)? else {
            return Ok(None);
        };
        if found.methods.iter().any(|method| Rc::ptr_eq(method, function)) {
            return Ok(Some(class.into()));
        }
        self.visit(
            class,
            || extends_itself(class),
            || {
                for parent in &found.parents {
                    if let Some(owner) = self.declaring(parent, function)? {
                        return Ok(Some(if self.is_trait(parent)? { class.into() } else { owner }));
                    }
                }

                Ok(None)
            },
        )
    }

    pub(super) fn is_trait(&self, class: &str) -> Result<bool> {
        Ok(self.find(class)?.is_some_and(|class| class.kind == ClassKind::Trait))
    }
}
