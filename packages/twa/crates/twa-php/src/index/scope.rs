use crate::declaration::{ClassDeclaration, Type};
use crate::late::ClassReference;
use crate::rows::Relative;
use twa_ir::graph::Name;

#[derive(Clone, Debug, PartialEq)]
pub struct Scope {
    pub class: Name,
    pub parent: Option<Name>,
}

impl Scope {
    pub fn of(declaration: &ClassDeclaration) -> Self {
        Self { class: declaration.name.clone(), parent: declaration.parent.clone() }
    }

    pub fn relative(&self, relative: Relative, called: &Name) -> Option<Name> {
        match relative {
            Relative::Scope => Some(self.class.clone()),
            Relative::Late => Some(called.clone()),
            Relative::Parent => self.parent.clone(),
        }
    }

    pub fn reference(&self, reference: &ClassReference, called: &Name) -> Option<Name> {
        match reference {
            ClassReference::Named(name) => Some(name.clone()),
            ClassReference::Relative(relative) => self.relative(*relative, called),
            ClassReference::Value(_) => None,
        }
    }

    pub fn hint(&self, hint: &Type) -> Type {
        let each = |members: &[Type]| members.iter().map(|member| self.hint(member)).collect();
        match hint {
            Type::Scope => Type::Class(self.class.clone()),
            Type::Parent => self.parent.clone().map_or(Type::Parent, Type::Class),
            Type::Nullable(inner) => Type::Nullable(Box::new(self.hint(inner))),
            Type::Union(members) => Type::Union(each(members)),
            Type::Intersection(members) => Type::Intersection(each(members)),
            hint => hint.clone(),
        }
    }
}
