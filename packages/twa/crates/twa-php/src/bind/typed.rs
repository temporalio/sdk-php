use super::content::is_cell;
use super::{Bind, Steps};
use crate::declaration::Type;
use crate::language::{Mode, Operator, Types};
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, Float, Instruction, Operand, Place, Reach, Row, Slot};
use twa_ir::value::{Atom, Content};

impl Bind<'_> {
    pub(super) fn result(&self, value: &Operand, steps: &mut Steps<'_>) -> Operand {
        let here = self.here(steps);
        let value = match value {
            Operand::Slot(slot) if steps.content(value).has(&Constant::Absent) => read(*slot, steps),
            value => steps.known(value),
        };
        let Some(hint) = here.result() else { return value };
        if is_cell(&steps.content(&value)) {
            return steps.unknown("Return", "a reference with a type", Reach::Values(vec![value]));
        }

        self.typed(&value, &hint, here.is_strict(), steps)
    }

    pub(super) fn typed(&self, value: &Operand, hint: &Type, is_strict: bool, steps: &mut Steps<'_>) -> Operand {
        let content = steps.content(value);
        let fitted = self.fitted(&content, hint, is_strict);
        if fitted.is_same() {
            return value.clone();
        }
        if let (Some(Atom::Constant(Constant::Int(number))), true) = (content.single(), Types::of(&fitted.content) == Types::FLOAT) {
            return Operand::Constant(Constant::Float(Float(*number as f64)));
        }
        let operator = if fitted.is_changed { Operator::Converted } else { Operator::Typed };

        steps.operator(operator, vec![value.clone(), Operand::text(hint.full_text()), Operand::bool(is_strict)])
    }

    pub(super) fn typed_effect(&self, row: &Row, operands: &[Content]) -> Option<Effect> {
        let (Some(Operator::Typed | Operator::Converted), [value, hint, is_strict]) = (Operator::of(row), operands) else { return None };
        let fitted = self.fitted(value, &Type::of(&super::text(hint)?)?, Types::of(is_strict) == Types::TRUE);

        Some(fitted.raises.with(fitted.content))
    }
}

fn read(slot: Slot, steps: &mut Steps<'_>) -> Operand {
    let mut content = steps.content(&Operand::Slot(slot)).without(&Constant::Absent);
    content.join(&Content::constant(Constant::Null), &mut vec![]);
    let value = steps.emit(Instruction::Load(Place::slot(slot), Mode::Value.row()));
    steps.learn(&value, content);

    value
}
