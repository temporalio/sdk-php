use super::{Bind, Made, Steps};
use crate::declaration::{Signature, Type, Visibility};
use crate::index::scope::Scope;
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name};
use twa_ir::value::Classes;

#[derive(Default)]
pub(super) struct Here {
    pub scope: Option<Rc<Scope>>,
    pub called: Option<Name>,
    pub signature: Option<Rc<Signature>>,
    pub routine: Option<FunctionId>,
}

impl Here {
    pub fn is_strict(&self) -> bool {
        self.signature.as_ref().is_some_and(|signature| signature.is_strict)
    }

    pub fn result(&self) -> Option<Type> {
        let hint = self.signature.as_ref()?.result.clone()?;

        Some(named(&hint, self.scope.as_deref(), self.called.as_ref()))
    }
}

pub(super) fn named(hint: &Type, scope: Option<&Scope>, called: Option<&Name>) -> Type {
    let hint = scope.map_or_else(|| hint.clone(), |scope| scope.hint(hint));

    called.map_or_else(|| hint.clone(), |called| with_called(&hint, called))
}

fn with_called(hint: &Type, called: &Name) -> Type {
    let each = |members: &[Type]| members.iter().map(|member| with_called(member, called)).collect();
    match hint {
        Type::Late => Type::Class(called.clone()),
        Type::Nullable(inner) => Type::Nullable(Box::new(with_called(inner, called))),
        Type::Union(members) => Type::Union(each(members)),
        Type::Intersection(members) => Type::Intersection(each(members)),
        hint => hint.clone(),
    }
}

impl Bind<'_> {
    pub(super) fn here(&self, steps: &Steps<'_>) -> Here {
        self.place_of(steps.facts.function())
    }

    pub(super) fn place_of(&self, function: FunctionId) -> Here {
        let (function, scope, called) = match self.made.get(function) {
            None => (function, None, None),
            Some(Made::Scoped { function, scope, called, .. }) => (function, Some(scope), Some(called)),
            Some(Made::Outside(function) | Made::Within { function, .. }) => return self.place_of(function),
            Some(_) => return Here::default(),
        };

        Here { scope, called, signature: Some(self.index.routine(function).signature.clone()), routine: Some(function) }
    }

    pub(super) fn is_visible(&self, visibility: Visibility, owner: &Scope, here: &Here) -> bool {
        let is_same = |scope: &Rc<Scope>| scope.class.eq_ignore_ascii_case(&owner.class);
        let is_related = |scope: &Rc<Scope>| self.is_a(&scope.class, &owner.class) || self.is_a(&owner.class, &scope.class);
        match visibility {
            Visibility::Public => true,
            Visibility::Protected => here.scope.as_ref().is_some_and(is_related),
            Visibility::Private => here.scope.as_ref().is_some_and(is_same),
        }
    }
}
