use super::{Act, Facts, construct};
use twa_ir::questions::losses;
use twa_php::language::drops_results;
use twa_temporal::sdk;

const TIMER: &str = "Temporal\\Workflow::timer";
const RESULT: &str = "Temporal\\Workflow\\ChildWorkflowStubInterface::getResult";
const OTHERS: &str = "a method that is not known";

impl Facts<'_> {
    pub fn lost_promises(&self) -> Vec<Act> {
        let act = |loss: twa_ir::questions::Loss| Act {
            context: loss.context,
            line: loss.line,
            construct: construct(&self.title(loss.callee).unwrap_or(loss.start)),
            unknown: (!loss.is_certain).then(|| OTHERS.into()),
        };

        losses(&self.bound, needs_yield, |row| sdk::method(row).is_some(), drops_results).into_iter().map(act).collect()
    }
}

pub fn needs_yield(row: &str) -> bool {
    matches!(row, TIMER | RESULT) || sdk::method(row).is_some_and(|method| method.awaits || method.operation.is_some() && !row.contains("Nexus"))
}
