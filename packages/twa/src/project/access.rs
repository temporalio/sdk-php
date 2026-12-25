use super::Project;
use crate::ast::{At, Class, Function, Property};
use crate::error::{Error, Result};
use std::rc::Rc;

impl Project {
    pub fn called_method(&self, at: &At, scope: &str, class: &str, name: &str) -> Result<Rc<Function>> {
        match self.private_method(scope, class, name)? {
            Some(method) => Ok(method),
            None => self.static_method(at, scope, class, name),
        }
    }

    pub fn private_method(&self, scope: &str, class: &str, name: &str) -> Result<Option<Rc<Function>>> {
        let own = if self.is_a(class, scope)? { self.method(scope, name)? } else { None };

        Ok(own.filter(|method| method.is_private && method.scope == scope))
    }

    pub fn static_method(&self, at: &At, scope: &str, class: &str, name: &str) -> Result<Rc<Function>> {
        let method = self.method_at(at, class, name)?;
        self.check_access(at, scope, (method.is_private, &method.scope), &format!("method {}::{name}()", method.scope))?;

        Ok(method)
    }

    pub fn check_constant(&self, at: &At, scope: &str, class: &str, name: &str) -> Result<()> {
        let scopes = self.scopes(class)?;
        let Some((declaring, _)) = scopes.first() else { return Ok(()) };
        let is_private = |class: &Class| class.constants.iter().any(|constant| constant.name == name && constant.is_private);
        let is_own = scopes.iter().any(|(other, class)| other == declaring && is_private(class));

        self.check_access(at, scope, (is_own, declaring), &format!("constant {declaring}::{name}"))
    }

    pub fn check_private_property(&self, at: &At, scope: &str, property: &Property) -> Result<()> {
        self.check_access(at, scope, (property.is_private, &property.scope), &format!("property {}::${}", property.scope, property.name))
    }

    pub fn check_access(&self, at: &At, scope: &str, (is_private, declaring): (bool, &str), member: &str) -> Result<()> {
        if is_private && declaring != scope {
            return Err(Error::at(at, format!("Unsupported use of the private {member} in the class {scope}")));
        }

        Ok(())
    }
}
