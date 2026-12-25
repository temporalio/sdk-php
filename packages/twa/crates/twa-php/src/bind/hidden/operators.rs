use super::super::Bind;
use super::super::fit::{Fits, scalars};
use super::super::text;
use super::AS_TEXT;
use crate::declaration::Type;
use crate::language::{Operator, Types};
use twa_ir::value::Content;
use twa_ir::values::{Gives, HiddenCall};

const SPREAD: usize = 1;

impl Bind<'_> {
    pub(super) fn hidden_in_operator(&self, operator: Operator, operands: &[Content]) -> Vec<HiddenCall> {
        match operator {
            Operator::Concat | Operator::Echo | Operator::ToText => {
                (0..operands.len()).filter_map(|position| self.hidden(position, operands, AS_TEXT, Gives::Operand)).collect()
            }
            Operator::Equal | Operator::NotEqual | Operator::Less | Operator::LessOrEqual | Operator::Compare => {
                [(0, 1), (1, 0)].into_iter().filter_map(|(own, other)| self.compared_as_text(own, other, operands)).collect()
            }
            Operator::Typed | Operator::Converted => self.converted_to_text(operands).into_iter().collect(),
            Operator::Spread => self.hidden_iteration(SPREAD, operands),
            _ => vec![],
        }
    }

    fn compared_as_text(&self, own: usize, other: usize, operands: &[Content]) -> Option<HiddenCall> {
        let types = Types::of(operands.get(other)?);
        let call = self.hidden(own, operands, AS_TEXT, Gives::Operand).filter(|_| types.has(Types::TEXT))?;

        Some(HiddenCall { is_certain: call.is_certain && types.is_only(Types::TEXT), ..call })
    }

    fn converted_to_text(&self, operands: &[Content]) -> Option<HiddenCall> {
        let [value, hint, is_strict] = operands else { return None };
        let hint = Type::of(&text(hint)?)?;
        if Types::of(is_strict) == Types::TRUE || !scalars(&hint).has(Types::TEXT) {
            return None;
        }
        let objects = value.keep(Content::has_objects);
        let converted = objects.keep(|part| self.fits(part, &hint) == Fits::Never);
        let call = self.hidden(0, std::slice::from_ref(&converted), AS_TEXT, Gives::Operand)?;

        Some(HiddenCall { is_certain: call.is_certain && converted == objects, ..call })
    }
}
