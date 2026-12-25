use super::Lowering;
use super::source::variable;
use crate::ast::{Kind, Node};
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn static_variables(&self, statement: &cst::Static) -> Kind {
        for item in statement.items.iter() {
            let calls = item.value().is_some_and(|value| self.expression(value).any(&mut |node| !is_constant_part(node)));
            if calls {
                return Kind::Unsupported("static variable with a value that is not constant");
            }
            self.statics.borrow_mut().push(variable(item.variable().name));
        }

        Kind::Nothing
    }
}

fn is_constant_part(node: &Node) -> bool {
    !matches!(node, Node::Function { .. } | Node::Method { .. } | Node::StaticMethod { .. } | Node::New { .. } | Node::Invoke { .. })
}
