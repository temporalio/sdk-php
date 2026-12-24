use super::Lowering;
use super::source::{text, variable};
use crate::ast::Node;
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn access(&self, access: &cst::Access) -> Node {
        let property = |owner, name: &cst::ClassLikeMemberSelector, nullsafe| match name {
            cst::ClassLikeMemberSelector::Identifier(name) => Node::Property { owner: self.boxed(owner), name: text(name.value), nullsafe },
            _ => Node::Unsupported("dynamic property"),
        };
        match access {
            cst::Access::Property(access) => property(access.object, &access.property, false),
            cst::Access::NullSafeProperty(access) => property(access.object, &access.property, true),
            cst::Access::StaticProperty(access) => match (self.class_reference(access.class), &access.property) {
                (Some(class), cst::Variable::Direct(property)) => Node::StaticProperty { class, name: variable(property.name) },
                _ => Node::Unsupported("static property"),
            },
            cst::Access::ClassConstant(access) => match (self.class_reference(access.class), &access.constant) {
                (Some(class), cst::ClassLikeConstantSelector::Identifier(name)) => Node::ClassConstant { class, name: text(name.value) },
                (None, cst::ClassLikeConstantSelector::Identifier(name)) if name.value == b"class" => Node::ClassOf(self.boxed(access.class)),
                _ => Node::Unsupported("dynamic constant"),
            },
        }
    }
}
