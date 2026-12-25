use super::Project;
use crate::ast::{Class, ClassKind};
use crate::error::Result;
use std::rc::Rc;

impl Project {
    pub(super) fn is_trait(&self, class: &str) -> Result<bool> {
        Ok(self.find(class)?.is_some_and(|class| class.kind == ClassKind::Trait))
    }

    pub fn scopes(&self, class: &str) -> Result<Vec<(String, Rc<Class>)>> {
        let mut scope = class.to_string();
        let mut result = vec![];
        for member in self.lineage(class)? {
            if member.kind != ClassKind::Trait {
                scope = member.name.clone();
            }
            result.push((scope.clone(), member));
        }

        Ok(result)
    }
}
