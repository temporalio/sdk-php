use super::super::Bind;
use twa_ir::value::Content;
use twa_ir::values::{Gives, HiddenCall};

const AGGREGATE: &str = "IteratorAggregate";
const ITERATOR: &str = "Iterator";
const STEPS: [&str; 5] = ["rewind", "valid", "current", "key", "next"];

impl Bind<'_> {
    pub(super) fn hidden_iteration(&self, operand: usize, operands: &[Content]) -> Vec<HiddenCall> {
        let source = self.hidden_of(AGGREGATE, operand, operands, "getIterator", Gives::Operand);
        let steps = STEPS.iter().filter_map(|step| self.hidden_of(ITERATOR, operand, operands, step, Gives::Nothing));

        source.into_iter().chain(steps).collect()
    }
}
