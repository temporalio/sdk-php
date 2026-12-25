use super::Types;
use super::environment::Environment;
use super::kind::Kind;
use crate::ast::{Expr, Node};
use crate::error::Result;
use std::rc::Rc;

impl<'a> Types<'a> {
    pub fn listed(&self, array: &Expr, environment: &Rc<Environment>) -> Result<Option<Rc<Environment>>> {
        let Node::Method { owner, name, arguments } = &array.node else { return Ok(None) };
        let holder = self.of(owner, environment)?;
        let Some(class) = holder.class.filter(|_| holder.kind == Kind::Object) else { return Ok(None) };
        let pairs = self.project.method(&class, name)?.and_then(|method| method.pairs.clone());

        pairs.map(|pairs| self.call(&class, &pairs, arguments, environment)).transpose()
    }
}
