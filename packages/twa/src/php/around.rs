use super::body::Body;
use super::callees::{Callee, Callees, Member, OfCaller, OwnerOfCaller, Wanted};
use crate::graph::FunctionId;
use mago_codex::ttype::atomic::TAtomic;
use mago_syntax::cst::{Expression, Variable};

impl<'arena> Body<'_, 'arena> {
    pub(super) fn for_class_of_caller(&self, method: FunctionId) -> Callee {
        match self.class() {
            Some(_) => Callee::ForClassOfCaller(method),
            None => Callee::ForAnyClass(method),
        }
    }

    pub(super) fn owner_of_caller(&self, class: &Expression<'arena>) -> Option<OwnerOfCaller> {
        let is_in_a_trait = self.class().is_some_and(|around| around.kind.is_trait());
        match class.unparenthesized() {
            Expression::Static(_) => Some(OwnerOfCaller::Static),
            Expression::Self_(_) if is_in_a_trait => Some(OwnerOfCaller::UserOfTrait),
            Expression::Parent(_) if is_in_a_trait => Some(OwnerOfCaller::ParentOfUser),
            _ => None,
        }
    }

    pub(super) fn object_of_caller(
        &self,
        object: &Expression<'arena>,
        atoms: &[&TAtomic],
    ) -> Option<OwnerOfCaller> {
        let is_of_caller = match object.unparenthesized() {
            Expression::Variable(Variable::Direct(variable)) => {
                variable.name == b"$this" && atoms.iter().all(|atomic| self.is_around(atomic))
            }
            Expression::Instantiation(new) => matches!(new.class, Expression::Static(_)),
            _ => false,
        };
        is_of_caller.then_some(OwnerOfCaller::Static)
    }

    fn is_around(&self, atomic: &TAtomic) -> bool {
        let name = match atomic {
            TAtomic::Object(object) => object.get_name(),
            _ => None,
        };
        let class = name.and_then(|name| self.classes.find(name.as_bytes()));
        class.zip(self.class()).is_some_and(|(class, around)| {
            class.name == around.name || class.all_parent_classes.contains(&around.name)
        })
    }

    pub(super) fn of_caller(
        &self,
        owner: Option<OwnerOfCaller>,
        member: Member,
        for_any_class: Callees,
    ) -> Callees {
        let Some((owner, around)) = owner.zip(self.class()) else {
            return for_any_class;
        };
        let wanted = Wanted {
            around: around.name,
            owner,
            member,
        };
        let of_caller = OfCaller {
            wanted,
            for_any_class,
        };
        Callee::OfCaller(Box::new(of_caller)).into()
    }
}
