use super::Types;
use super::environment::Environment;
use super::kind::Kind;
use crate::ast::{At, Expr, Node};
use crate::error::Result;
use crate::parser::getter_name;
use std::rc::Rc;

impl Types<'_> {
    pub fn hooked_read(&self, at: &At, owner: &Expr, name: &str, environment: &Rc<Environment>) -> Result<Option<Expr>> {
        let holder = self.of(owner, environment)?;
        let Some(class) = holder.class.filter(|_| holder.kind == Kind::Object && !holder.nullable && holder.classes.is_empty()) else { return Ok(None) };
        let getter = getter_name(name);
        if environment.function.name == getter || self.project.property(&class, name)?.is_none_or(|property| !property.is_hooked) {
            return Ok(None);
        }
        let changes = |node: &Node| crate::compiler::is_write(node) || matches!(node, Node::Yield(_) | Node::YieldFrom(_));
        let hook = self.project.method(&class, &getter)?.filter(|hook| !hook.body.iter().any(|statement| statement.any(&mut |node| changes(node))));

        Ok(hook.map(|_| Expr { at: at.clone(), node: Node::Method { owner: Box::new(owner.clone()), name: getter, arguments: vec![] } }))
    }
}
