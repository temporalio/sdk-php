use crate::ast::{Expr, Kind, Node, Statement};
use crate::error::Result;
use crate::types::{Environment, Types};
use std::rc::Rc;

impl Types<'_> {
    pub fn returned_class(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Option<String>> {
        let name = match &expression.node {
            Node::Method { owner, name, .. } if matches!(&owner.node, Node::Variable(this) if this == "this") => name,
            Node::StaticMethod { class, name, .. } if class == "self" || class == "static" => name,
            _ => return Ok(None),
        };
        let class = &environment.class;
        let Some(method) = self.project.method(class, name)? else { return Ok(None) };
        let [Statement { kind: Kind::Return(Some(value)), .. }] = method.body.as_slice() else { return Ok(None) };

        Ok(self.project.text(value, &self.project.scope(class, &method)?).ok())
    }
}
