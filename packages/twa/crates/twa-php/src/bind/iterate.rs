use super::access::Action;
use super::content::is_cell;
use super::made::Made;
use super::{Bind, Steps};
use crate::language::{Mode, Operator, Types};
use crate::late::{Iteration, Passed};
use twa_ir::graph::{Argument, Instruction, Link, Name, Operand, Place, Reach, Slot};
use twa_ir::value::{Atom, Classes, Content, Kinds};

const PROPERTIES: &str = "a loop over the properties of an object";

impl Bind<'_> {
    pub(super) fn iterate(&self, iteration: Iteration, passed: &Passed, position: Slot, steps: &mut Steps<'_>) -> Operand {
        let source = match passed {
            Passed::Place(place) => match self.reach(place, Action::Refer, false, steps) {
                Ok(reached) => steps.emit(Instruction::Refer(reached.place)),
                Err(refused) => return refused.unknown(steps),
            },
            Passed::Value(value) if iteration == Iteration::StartShared => steps.emit(Instruction::Refer(Place::value(value.clone()))),
            Passed::Value(value) | Passed::Result(value) | Passed::Temporary(value) | Passed::Spread(value) => value.clone(),
        };
        let content = steps.content(&source);
        let is_shared = matches!(iteration, Iteration::StartShared | Iteration::SharedItem) || is_cell(&content);
        if is_shared || self.has_plain_object(&content) || self.can_iterate(&content) {
            if !is_shared && self.has_plain_object(&content) {
                return steps.unknown("Foreach", PROPERTIES, Reach::Values(vec![source]));
            }

            return self.turn(iteration, source, is_shared, position, steps);
        }
        let now = Operand::Slot(position);
        match iteration {
            Iteration::Next => {
                let next = next(position, steps);
                let count = steps.operator(Operator::Count, vec![source]);

                steps.operator(Operator::LessOrEqual, vec![next, count])
            }
            Iteration::Item => steps.operator(Operator::ItemAt, vec![source, now]),
            Iteration::Key => steps.operator(Operator::KeyAt, vec![source, now]),
            Iteration::Start | Iteration::StartShared | Iteration::SharedItem => {
                steps.run(Instruction::Store(Place::slot(position), Operand::int(0)));
                let operator = if Types::of(&content).is_only(Types::ARRAY) { Operator::Copy } else { Operator::Items };

                steps.operator(operator, vec![source])
            }
        }
    }

    fn turn(&self, iteration: Iteration, source: Operand, is_shared: bool, position: Slot, steps: &mut Steps<'_>) -> Operand {
        let now = match iteration {
            Iteration::Start => {
                steps.run(Instruction::Store(Place::slot(position), Operand::int(0)));

                Operand::int(0)
            }
            Iteration::StartShared => {
                let first = steps.operator(Operator::Array, vec![Operand::int(0), Operand::NULL]);
                steps.run(Instruction::Store(Place::slot(position), first));

                Operand::int(0)
            }
            Iteration::Next if is_shared => {
                let following = Operand::Function(self.add(Made::Following));
                let next = steps.emit(Instruction::Call(following, vec![Argument::Value(source.clone()), Argument::Value(Operand::Slot(position))]));
                steps.run(Instruction::Store(Place::slot(position), next));

                shared_position(position, steps)
            }
            Iteration::Next => next(position, steps),
            Iteration::Item | Iteration::SharedItem | Iteration::Key if is_shared => shared_position(position, steps),
            Iteration::Item | Iteration::SharedItem | Iteration::Key => Operand::Slot(position),
        };
        let turn = Operand::Function(self.add(Made::Turn { iteration, is_shared }));

        steps.emit(Instruction::Call(turn, vec![Argument::Value(source), Argument::Value(now)]))
    }

    fn can_iterate(&self, content: &Content) -> bool {
        let is_iterator = |class: &Name| Classes::is_a(self, class, "Traversable");

        content.kinds().has(Kinds::OBJECT) || content.atoms().iter().any(|atom| !atom.is_constant()) || content.classes().iter().any(is_iterator)
    }

    fn has_plain_object(&self, content: &Content) -> bool {
        let has_hook = |class: &Name| self.index.class(class).is_ok_and(|class| class.properties.values().any(|property| property.get.is_some()));
        let has_hooks = content.classes().iter().any(has_hook);
        let has_own = content.atoms().iter().any(|atom| match atom {
            Atom::Object(_, class) => !Classes::is_a(self, class, "Traversable"),
            Atom::Function(_) | Atom::Closure(..) | Atom::Method(..) => true,
            Atom::Constant(_) | Atom::Coroutine(_) | Atom::Cell(_) => false,
        });

        has_hooks || has_own
    }
}

fn next(position: Slot, steps: &mut Steps<'_>) -> Operand {
    let next = steps.operator(Operator::Add, vec![Operand::Slot(position), Operand::int(1)]);
    steps.run(Instruction::Store(Place::slot(position), next.clone()));

    next
}

fn shared_position(position: Slot, steps: &mut Steps<'_>) -> Operand {
    steps.emit(Instruction::Load(Place::slot(position).with(Link::Index(Operand::int(0))), Mode::Value.row()))
}
