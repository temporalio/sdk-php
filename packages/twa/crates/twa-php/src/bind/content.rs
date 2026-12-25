use crate::declaration::Type;
use crate::index::value::Value;
use crate::language::Types;
use twa_ir::value::{Atom, Content, Kinds};

const CLOSURE: &str = "Closure";

pub fn content(hint: Option<&Type>) -> Content {
    let Some(hint) = hint else { return Content::any() };
    match hint {
        Type::Class(name) if name.eq_ignore_ascii_case(CLOSURE) => Content::any_of(Kinds::FUNCTION),
        Type::Class(name) => Content::instance(name.clone()),
        Type::Null | Type::Void => Types::NULL.content(),
        Type::Bool => Types::BOOL.content(),
        Type::True => Types::TRUE.content(),
        Type::False => Types::FALSE.content(),
        Type::Int => Types::INT.content(),
        Type::Float => Types::FLOAT.content(),
        Type::Text => Types::TEXT.content(),
        Type::Array => Types::ARRAY.content(),
        Type::Callable => (Types::CLOSURE | Types::TEXT | Types::ARRAY | Types::OBJECT).content(),
        Type::Iterable => (Types::ARRAY | Types::OBJECT).content(),
        Type::Object | Type::Late | Type::Scope | Type::Parent => Types::ANY_OBJECT.content(),
        Type::Mixed => Content::any(),
        Type::Never => Content::default(),
        Type::Nullable(inner) => joined([&Type::Null, inner]),
        Type::Union(members) => joined(members),
        Type::Intersection(members) => members.first().map_or_else(Content::any, |first| content(Some(first))),
    }
}

fn joined<'t>(members: impl IntoIterator<Item = &'t Type>) -> Content {
    let mut all = Content::default();
    for member in members {
        all.join(&content(Some(member)), &mut vec![]);
    }

    all
}

pub(super) fn written(value: &Value) -> Option<Content> {
    Some(match value {
        Value::Constant(value) => Content::constant(value.clone()),
        Value::Array(_) => Types::ARRAY.content(),
        Value::Case { class, .. } | Value::Object { class, .. } => Content::instance(class.clone()),
        Value::Closure(_) => Types::CLOSURE.content(),
        Value::GlobalConstant(_) | Value::Missing(_) | Value::Unknown(_) => return None,
    })
}

pub(super) fn is_cell(content: &Content) -> bool {
    content.atoms().last().is_some_and(|atom| matches!(atom, Atom::Cell(_)))
}
