use crate::ast::{Expr, Kind, Node, Statement};
use crate::error::Result;
use crate::project::has_late_constant;
use crate::types::{Environment, Types};
use std::rc::Rc;

impl Types<'_> {
    pub fn returned_class(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Option<String>> {
        let (class, name) = match &expression.node {
            Node::Method { owner, name, .. } if matches!(&owner.node, Node::Variable(this) if this == "this") => ("static", name),
            Node::StaticMethod { class, name, .. } if class == "self" || class == "static" => (class.as_str(), name),
            _ => return Ok(None),
        };
        let Some(method) = self.resolved_method(class, name, environment)? else { return Ok(None) };
        let [Statement { kind: Kind::Return(Some(value)), .. }] = method.body.as_slice() else { return Ok(None) };

        let scope = if has_late_constant(value) { &environment.class } else { &method.scope };

        Ok(self.project.text(value, scope).ok())
    }
}
