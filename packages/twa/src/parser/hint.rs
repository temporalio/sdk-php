use super::Lowering;
use crate::ast::Hint;
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn hint(&self, hint: &cst::Hint) -> Hint {
        match hint {
            cst::Hint::Identifier(identifier) => Hint::Name(self.class_name(identifier)),
            cst::Hint::Parenthesized(inner) => self.hint(inner.hint),
            cst::Hint::Nullable(inner) => Hint::Nullable(Box::new(self.hint(inner.hint))),
            cst::Hint::Union(union) => {
                let mut members = vec![];
                let mut is_nullable = false;
                for member in [self.hint(union.left), self.hint(union.right)] {
                    match member {
                        Hint::Name(name) if name == "null" => is_nullable = true,
                        Hint::Nullable(inner) => {
                            is_nullable = true;
                            members.extend(flatten(*inner));
                        }
                        other => members.extend(flatten(other)),
                    }
                }
                let joined = if members.len() == 1 { members.remove(0) } else { Hint::Union(members) };
                if is_nullable { Hint::Nullable(Box::new(joined)) } else { joined }
            }
            cst::Hint::Array(_) => Hint::Name("array".into()),
            cst::Hint::Callable(_) => Hint::Name("callable".into()),
            cst::Hint::Null(_) => Hint::Name("null".into()),
            cst::Hint::Void(_) => Hint::Name("void".into()),
            cst::Hint::True(_) => Hint::Name("true".into()),
            cst::Hint::False(_) => Hint::Name("false".into()),
            cst::Hint::Bool(_) => Hint::Name("bool".into()),
            cst::Hint::Integer(_) => Hint::Name("int".into()),
            cst::Hint::Float(_) => Hint::Name("float".into()),
            cst::Hint::String(_) => Hint::Name("string".into()),
            cst::Hint::Static(_) => Hint::Name("static".into()),
            cst::Hint::Mixed(_) => Hint::Name("mixed".into()),
            cst::Hint::Self_(_) => Hint::Name("self".into()),
            cst::Hint::Object(_) => Hint::Object,
            _ => Hint::Other,
        }
    }
}

pub(super) fn flatten(hint: Hint) -> Vec<Hint> {
    match hint {
        Hint::Union(members) => members,
        other => vec![other],
    }
}
