use crate::declaration::Type;
use mago_names::kind::NameKind;
use mago_names::scope::NamespaceScope;
use mago_phpdoc_syntax::cst::r#type::{self as own, ReferenceKind};
use twa_ir::graph::Name;

pub(super) struct Names<'a> {
    pub scope: &'a NamespaceScope,
    pub local: &'a [Name],
}

impl Names<'_> {
    pub fn hint(&self, hint: &own::Type<'_>) -> Type {
        use own::Type as Own;
        match hint {
            Own::Parenthesized(inner) => self.hint(inner.inner),
            Own::Nullable(inner) => Type::Nullable(Box::new(self.hint(inner.inner))),
            Own::Union(own) => Type::Union([own.left, own.right].map(|side| self.hint(side)).into()),
            Own::Intersection(own) => Type::Intersection([own.left, own.right].map(|side| self.hint(side)).into()),
            Own::Conditional(own) => Type::Union([own.then, own.r#else].map(|side| self.hint(side)).into()),
            Own::Reference(own) => self.reference(&own.kind),
            Own::ThisVariable(_) => Type::Late,
            Own::Null(_) => Type::Null,
            Own::Void(_) => Type::Void,
            Own::Never(_) => Type::Never,
            Own::True(_) => Type::True,
            Own::False(_) => Type::False,
            Own::Bool(_) => Type::Bool,
            Own::Float(_) => Type::Float,
            Own::Int(_) => Type::Int,
            Own::String(_) => Type::Text,
            Own::Object(_) => Type::Object,
            Own::Iterable(_) => Type::Iterable,
            Own::Callable(_) => Type::Callable,
            Own::Array(_) | Own::NonEmptyArray(_) | Own::AssociativeArray(_) | Own::List(_) | Own::NonEmptyList(_) | Own::Slice(_) => Type::Array,
            _ => Type::Mixed,
        }
    }

    fn reference(&self, kind: &ReferenceKind<'_>) -> Type {
        match kind {
            ReferenceKind::Self_(_) => Type::Scope,
            ReferenceKind::Static(_) => Type::Late,
            ReferenceKind::Parent(_) => Type::Parent,
            ReferenceKind::Identifier(name) if self.local.iter().any(|local| local.as_bytes() == name.value) => Type::Mixed,
            ReferenceKind::Identifier(name) => Type::Class(String::from_utf8_lossy(&self.scope.resolve(NameKind::Default, name.value).0).into()),
        }
    }
}
