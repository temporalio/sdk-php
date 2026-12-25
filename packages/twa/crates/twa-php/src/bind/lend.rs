use super::access::{Action, Asked};
use super::target::classes;
use super::{Bind, Steps};
use crate::index::class::Class;
use crate::language::Types;
use crate::late::{Called, Callee};
use twa_ir::graph::{self, Argument, Instruction, Link, Name, Nothing, Operand, Passing, Reach};
use twa_ir::value::Kinds;
use twa_ir::values::Language;

impl Bind<'_> {
    pub(super) fn lent(&self, called: &Called, steps: &mut Steps<'_>) -> Reach<Nothing> {
        if matches!(called.callee, Callee::ParentHook { .. }) {
            return Reach::Frame;
        }
        let mut values = self.reached(called, steps);
        let mut places = vec![];
        let receiver = self.routine(steps.facts.function()).receiver;
        for (position, place) in &called.places {
            let name = match called.arguments.get(*position) {
                Some(Argument::Named(name, _)) => Some(name),
                _ => None,
            };
            if self.takes_only_a_value(&called.callee, *position, name, steps) {
                continue;
            }
            let Ok(place) = self.place(place, steps) else { return Reach::Frame };
            if place.links.is_empty() && matches!(place.base, graph::Base::Slot(slot) if receiver == Some(slot)) {
                continue;
            }
            match self.owner_that_hides(&place, steps) {
                Some(owner) => values.push(owner),
                None => places.push(place),
            }
        }

        if places.is_empty() { Reach::Values(values) } else { Reach::Places(values, places) }
    }

    pub(super) fn values_here(&self, steps: &Steps<'_>) -> Vec<Operand> {
        (0..self.routine(steps.facts.function()).slots.len()).map(Operand::Slot).collect()
    }

    fn takes_only_a_value(&self, callee: &Callee, position: usize, name: Option<&Name>, steps: &Steps<'_>) -> bool {
        let Callee::Method { receiver, name: method } = callee else { return false };
        let (content, Some(method)) = (steps.content(receiver), steps.text(method)) else { return false };
        let classes = classes(&content);

        !classes.is_empty()
            && !content.kinds().has(Kinds::OBJECT | Kinds::FUNCTION)
            && classes.iter().all(|class| self.index.class(class).is_ok_and(|class| self.declares_a_value(&class, &method, position, name)))
    }

    fn declares_a_value(&self, class: &Class, method: &str, position: usize, name: Option<&Name>) -> bool {
        let Ok(Some(method)) = class.method(method) else { return false };
        let declared = self.index.routine(method.function);
        let parameters = &declared.routine.parameters;
        let own = match name {
            Some(name) => parameters.iter().find(|parameter| declared.routine.slots[parameter.slot] == *name),
            None => parameters.get(position).or_else(|| parameters.last().filter(|last| last.is_variadic)),
        };

        own.is_some_and(|own| own.passing == Passing::Value)
    }

    fn owner_that_hides(&self, place: &graph::Place<Nothing>, steps: &mut Steps<'_>) -> Option<Operand> {
        let here = self.here(steps);
        for (position, link) in place.links.iter().enumerate() {
            let owner = graph::Place { base: place.base.clone(), links: place.links[..position].to_vec() };
            let content = steps.facts.place(&owner).content;
            let is_hidden = match link {
                Link::Field(name) => {
                    let now = steps.facts.place(&owner.clone().with(link.clone())).content;
                    let action = Action::Refer.at(place.links.get(position + 1));

                    steps
                        .text(name)
                        .is_none_or(|name| self.properties(&content, &Asked { name: &name, action, is_first: false, now: &now, here: &here }).is_err())
                }
                Link::Index(_) | Link::Append => Types::of(&content).is_only(Types::ANY_OBJECT),
            };
            if is_hidden {
                return Some(steps.emit(Instruction::Load(owner, crate::language::Mode::Quiet.row())));
            }
        }

        None
    }
}
