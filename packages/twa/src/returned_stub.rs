use crate::ast::{Expr, Node};
use crate::error::Result;
use crate::types::{Environment, Kind, Types, single_return};
use std::rc::Rc;

impl Types<'_> {
    pub fn returns_unknown_stub(&self, call: &Expr, environment: &Rc<Environment>) -> Result<bool> {
        let called = match &call.node {
            Node::StaticMethod { class, name, arguments } => self.static_call(class, name, arguments, environment)?,
            Node::Method { owner, name, arguments } => match self.of(owner, environment)?.class {
                Some(class) if self.project.is_own(&class) => self.static_call(&class, name, arguments, environment)?,
                _ => None,
            },
            _ => None,
        };
        let Some((method, inner)) = called.filter(|(method, _)| !method.body.is_empty()) else { return Ok(false) };
        let Some(returned) = single_return(&method) else { return Ok(false) };

        Ok(self.of(returned, &inner)?.kind != Kind::Child)
    }
}
