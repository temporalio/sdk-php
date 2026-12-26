use super::{Certainty, Table};
use crate::model::code::{Act, StepId};
use std::collections::BTreeSet;

impl Table<'_> {
    pub fn can_end_without_a_wait(&self, step: StepId) -> bool {
        if self.certainty == Certainty::Possible {
            return false;
        }
        let mut left = self.code.steps[step].to.clone();
        let mut passed = BTreeSet::new();
        while let Some(step) = left.pop() {
            match self.code.steps[step].act {
                Act::End(_) => return true,
                Act::Wait(..) | Act::WaitForHandlers => {}
                _ => {
                    if passed.insert(step) {
                        left.extend(&self.code.steps[step].to);
                    }
                }
            }
        }
        false
    }
}
