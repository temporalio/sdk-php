use super::Kind;
use super::Type;
use crate::ast::Node;
use crate::ast::expression::Argument;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    Identical,
    Equal,
}

pub fn membership(arguments: &[Argument], needle: &Type, array: &Type) -> Option<Membership> {
    let element = array.element_or_mixed();
    let fits = |is_comparable: fn(&Type) -> bool| array.kind == Kind::Array && !array.nullable && is_comparable(needle) && is_comparable(&element);
    match arguments.get(2).map(|argument| &argument.value.node) {
        Some(Node::Bool(true)) => fits(has_identity).then_some(Membership::Identical),
        None | Some(Node::Bool(false)) => fits(has_equality).then_some(Membership::Equal),
        _ => None,
    }
}

fn has_identity(kind: &Type) -> bool {
    !kind.is_opaque() && kind.kind != Kind::Throwable && kind.class.as_deref() != Some("float")
}

fn has_equality(kind: &Type) -> bool {
    kind.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Never]) || kind.kind == Kind::Mixed && kind.class.is_none()
}
