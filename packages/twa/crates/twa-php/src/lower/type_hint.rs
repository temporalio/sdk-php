use super::Unit;
use crate::declaration::Type;
use mago_syntax::cst::Hint;

impl Unit<'_> {
    pub fn hint(&self, hint: &Hint) -> Type {
        match hint {
            Hint::Identifier(identifier) => Type::Class(self.resolved(identifier)),
            Hint::Parenthesized(inner) => self.hint(inner.hint),
            Hint::Nullable(inner) => Type::Nullable(Box::new(self.hint(inner.hint))),
            Hint::Union(union) => {
                let mut members = vec![];
                for side in [union.left, union.right] {
                    match self.hint(side) {
                        Type::Union(inner) => members.extend(inner),
                        Type::Nullable(inner) => members.extend([*inner, Type::Null]),
                        other => members.push(other),
                    }
                }

                union_type(members)
            }
            Hint::Intersection(intersection) => {
                let mut members = vec![];
                for side in [intersection.left, intersection.right] {
                    match self.hint(side) {
                        Type::Intersection(inner) => members.extend(inner),
                        other => members.push(other),
                    }
                }

                Type::Intersection(members)
            }
            Hint::Null(_) => Type::Null,
            Hint::True(_) => Type::True,
            Hint::False(_) => Type::False,
            Hint::Array(_) => Type::Array,
            Hint::Callable(_) => Type::Callable,
            Hint::Static(_) => Type::Late,
            Hint::Self_(_) => Type::Scope,
            Hint::Parent(_) => Type::Parent,
            Hint::Void(_) => Type::Void,
            Hint::Never(_) => Type::Never,
            Hint::Float(_) => Type::Float,
            Hint::Bool(_) => Type::Bool,
            Hint::Integer(_) => Type::Int,
            Hint::String(_) => Type::Text,
            Hint::Object(_) => Type::Object,
            Hint::Mixed(_) => Type::Mixed,
            Hint::Iterable(_) => Type::Iterable,
        }
    }
}

fn union_type(members: Vec<Type>) -> Type {
    if let [first, second] = members.as_slice() {
        match (first, second) {
            (Type::Null, other) | (other, Type::Null) if !matches!(other, Type::Intersection(_) | Type::Null) => {
                return Type::Nullable(Box::new(other.clone()));
            }
            _ => {}
        }
    }

    Type::Union(members)
}
