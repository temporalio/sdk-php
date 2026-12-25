use super::here::named;
use super::target::CONSTRUCTOR;
use super::{Bind, Steps};
use crate::comment::Claim;
use crate::declaration::Type;
use crate::index::class::Class;
use crate::index::scope::Scope;
use crate::language::Operator;
use crate::late::{self, Callee};
use std::rc::Rc;
use twa_ir::effect::Effect;
use twa_ir::graph::{FunctionId, Instruction, Name, Operand, Row};
use twa_ir::value::Content;

pub(super) struct Claimed {
    hint: Type,
    source: String,
}

impl Claimed {
    pub fn instruction(&self, value: Operand) -> late::Instruction {
        Instruction::Compute(Operator::Claimed.row(), self.operands(value))
    }

    fn operands(&self, value: Operand) -> Vec<Operand> {
        vec![value, Operand::text(self.hint.full_text()), Operand::text(&*self.source)]
    }

    fn named(self, scope: &Rc<Scope>, class: &Name) -> Self {
        Self { hint: named(&self.hint, Some(scope), Some(class)), ..self }
    }
}

impl Bind<'_> {
    pub(super) fn claim_of_body(&self, function: FunctionId) -> Option<Claimed> {
        let here = self.place_of(function);
        let claimed = self.claim_of_result(self.source(function))?;
        let hint = named(&claimed.hint, here.scope.as_deref(), here.called.as_ref());

        self.is_known(&hint).then_some(Claimed { hint, ..claimed })
    }

    pub(super) fn claimed(&self, value: Operand, callee: &Callee, steps: &mut Steps<'_>) -> Operand {
        match self.claim_of_call(callee, steps) {
            Some(claimed) => steps.operator(Operator::Claimed, claimed.operands(value)),
            None => value,
        }
    }

    pub(super) fn claimed_effect(&self, row: &Row, operands: &[Content]) -> Option<Effect> {
        let (Some(Operator::Claimed), [_, hint, _]) = (Operator::of(row), operands) else { return None };

        Some(Effect::pure(super::content(Some(&Type::of(&super::text(hint)?)?))))
    }

    fn claim_of_result(&self, function: FunctionId) -> Option<Claimed> {
        let unit = self.index.unit_with(function)?;
        let routine = self.index.routine(function);
        let claims = self.index.claims(&unit.path);
        let claim = claims.result(routine.signature.line, &routine.routine.name).filter(|_| !routine.routine.name.eq_ignore_ascii_case(CONSTRUCTOR));

        claim.map(|claim| claimed(claim, &routine.routine.name, &unit.path))
    }

    fn is_known(&self, hint: &Type) -> bool {
        match hint {
            Type::Class(name) => self.index.class(name).is_ok(),
            Type::Nullable(inner) => self.is_known(inner),
            Type::Union(members) => members.iter().all(|member| matches!(member, Type::Null | Type::False) || self.is_known(member)),
            Type::Intersection(members) => members.iter().all(|member| self.is_known(member)),
            _ => false,
        }
    }

    fn claim_of_call(&self, callee: &Callee, steps: &mut Steps<'_>) -> Option<Claimed> {
        let (classes, name) = match callee {
            Callee::Method { receiver, name } => (self.possible_classes(&steps.content(receiver)), name),
            Callee::ClassMethod { class, name } => (self.referred(class, steps), name),
            Callee::Above { class, name, .. } => (vec![class.clone()], name),
            Callee::Function(_) | Callee::Value(_) | Callee::ParentHook { .. } | Callee::New(_) => return None,
        };
        let name = steps.text(name)?;
        let mut all = classes.iter().map(|class| self.claim_of_method(class, &name));
        let first = all.next()??;

        all.all(|other| other.is_some_and(|other| other.hint == first.hint)).then_some(first).filter(|claimed| self.is_known(&claimed.hint))
    }

    fn claim_of_method(&self, class: &Name, name: &str) -> Option<Claimed> {
        let class = self.index.class(class).ok()?;
        let Some(method) = class.method(name).ok()? else { return self.claim_of_class(&class, name, class.name()) };
        if method.signature.result.is_some() {
            return None;
        }

        Some(self.claim_of_result(method.function)?.named(&method.scope, class.name()))
    }

    fn claim_of_class(&self, class: &Rc<Class>, name: &str, called: &Name) -> Option<Claimed> {
        let path = &class.declaration.path;
        let own = self.index.claims(path).method(class.name(), name).map(|claim| claimed(claim, name, path).named(&class.scope, called));
        let mut above = class.traits.iter().chain(&class.parent).chain(&class.interfaces);

        own.or_else(|| above.find_map(|class| self.claim_of_class(class, name, called)))
    }
}

fn claimed(claim: &Claim, name: &str, path: &Name) -> Claimed {
    Claimed { hint: claim.hint.clone(), source: format!("the comment {} {name} at {path}:{}", claim.tag, claim.line) }
}
