use super::call::owner;
use super::here::Here;
use super::target::CONSTRUCTOR;
use super::{Bind, Steps};
use crate::language::Mode;
use crate::late::{Called, Callee};
use twa_ir::graph::{Creation, Instruction, Key, Link, Name, Operand, Place};

impl Bind<'_> {
    pub(super) fn reached(&self, called: &Called, steps: &mut Steps<'_>) -> Vec<Operand> {
        let here = self.here(steps);
        let mut values = match &called.callee {
            Callee::Method { receiver, name } if steps.text(name).is_none_or(|name| name.eq_ignore_ascii_case(CONSTRUCTOR)) => {
                self.with_methods(receiver.clone(), &here, steps)
            }
            Callee::Method { receiver, .. } => vec![receiver.clone()],
            Callee::Value(value) => {
                let functions = self.functions_with_a_name(&steps.content(value)).into_iter().map(Operand::Function);

                functions.chain(self.of_pair(value, &here, steps)).collect()
            }
            Callee::ClassMethod { class, name } if steps.text(name).is_none() => {
                self.referred(class, steps).iter().flat_map(|class| self.static_methods(class, &here)).collect()
            }
            Callee::Above { class, name, object, .. } if steps.text(name).is_none() => {
                let own = object.as_ref().map(|object| self.with_methods(object.clone(), &here, steps));

                own.unwrap_or_else(|| self.static_methods(class, &here))
            }
            callee => owner(callee).cloned().into_iter().collect(),
        };
        values.extend(called.arguments.iter().map(|argument| argument.operand().clone()));

        values
    }

    fn of_pair(&self, value: &Operand, here: &Here, steps: &mut Steps<'_>) -> Vec<Operand> {
        let owner = steps.content(value).array().map(|shape| shape.get(Some(&Key::Int(0)), &mut vec![]).content);
        let Some(owner) = owner.filter(|owner| owner.has_objects()) else { return vec![value.clone()] };
        let place = Place::value(value.clone()).with(Link::Index(Operand::int(0)));
        let receiver = steps.emit(Instruction::Load(place, Mode::Value.row()));
        steps.learn(&receiver, owner);

        self.with_methods(receiver, here, steps)
    }

    fn with_methods(&self, receiver: Operand, here: &Here, steps: &mut Steps<'_>) -> Vec<Operand> {
        let mut values = vec![receiver.clone()];
        for class in self.possible_classes(&steps.content(&receiver)) {
            for (_, function) in self.methods(&class, here).into_iter().filter(|(is_static, _)| !is_static) {
                let targets = vec![(class.clone(), function)];
                values.push(steps.emit(Instruction::New(Creation::Method { owner: receiver.clone(), targets })));
            }
            values.extend(self.static_methods(&class, here));
        }

        values
    }

    fn static_methods(&self, class: &Name, here: &Here) -> Vec<Operand> {
        self.methods(class, here).into_iter().filter(|(is_static, _)| *is_static).map(|(_, function)| Operand::Function(function)).collect()
    }
}
