mod arguments;
mod items;
mod magic;
mod member;
mod offset;
mod property;
mod steps;
mod text;
mod value;

pub use steps::Uses;

use super::body::Body;
use magic::CLONE;
use mago_syntax::cst::{Access, ForeachTarget, Node};
use steps::{EXISTS, EXISTS_AND_READ, READ_AND_WRITE, REMOVE};

impl<'arena> Body<'_, 'arena> {
    pub(super) fn implicit(&mut self, node: Node<'arena, 'arena>) {
        match node {
            Node::DeclareItem(item) => self.declare(item),
            Node::Assignment(assignment) => self.assignment(assignment),
            Node::UnaryPrefix(unary) => self.prefix(unary),
            Node::UnaryPostfix(unary) => self.uses.add(unary.operand, READ_AND_WRITE),
            Node::Binary(binary) => self.binary(binary),
            Node::IssetConstruct(isset) => {
                let values = isset.values.iter();
                values.for_each(|value| self.uses.add(value, EXISTS));
            }
            Node::EmptyConstruct(empty) => self.uses.add(empty.value, EXISTS_AND_READ),
            Node::Unset(unset) => {
                let values = unset.values.iter();
                values.for_each(|value| self.uses.add(value, REMOVE));
            }
            Node::CompositeString(text) => self.interpolate(text),
            Node::Echo(echo) => self.make_texts(echo.values.iter().copied()),
            Node::EchoTag(echo) => self.make_texts(echo.values.iter().copied()),
            Node::ArrayAccess(access) => self.offset(access, access.array),
            Node::ArrayAppend(append) => self.offset(append, append.array),
            Node::Access(Access::Property(access)) => {
                self.property(access, access.object, &access.property);
            }
            Node::Access(Access::NullSafeProperty(access)) => {
                self.property(access, access.object, &access.property);
            }
            Node::ForeachTarget(ForeachTarget::Value(target)) => self.write(target.value),
            Node::ForeachTarget(ForeachTarget::KeyValue(target)) => {
                self.write(target.key);
                self.write(target.value);
            }
            Node::Foreach(foreach) => self.walk_items(foreach.expression),
            Node::YieldFrom(from) => self.walk_items(from.iterator),
            Node::VariadicArrayElement(items) => self.walk_items(items.value),
            Node::Clone(clone) => self.call_magic(clone.object, CLONE),
            _ => {}
        }
    }
}
