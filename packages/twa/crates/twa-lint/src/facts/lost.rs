use super::{Act, Facts, construct};
use twa_ir::engine::ContextId;
use twa_ir::graph::Name;
use twa_ir::questions::{Loss, Results, losses};
use twa_ir::values::BoundRoutine;
use twa_php::language::drops_results;
use twa_temporal::sdk;

const OTHERS: &str = "a method that is not known";
const CLOSURE: &str = "{closure}";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    Promise,
    Lock,
    Generator,
}

struct Wanted<'a> {
    facts: &'a Facts<'a>,
    lost: Lost,
}

impl Facts<'_> {
    pub fn lost(&self, lost: Lost) -> Vec<Act> {
        let act = |loss: Loss| Act {
            context: loss.context,
            line: loss.line,
            construct: construct(&self.title(loss.callee).unwrap_or(loss.start)),
            unknown: (!loss.is_certain).then(|| OTHERS.into()),
        };

        losses(&self.bound, &Wanted { facts: self, lost }).into_iter().map(act).collect()
    }
}

impl Results for Wanted<'_> {
    fn is_of_row(&self, row: &str) -> bool {
        self.lost == Lost::Promise && sdk::is_waited(row)
    }

    fn of_routine(&self, context: ContextId, own: &BoundRoutine) -> Option<Name> {
        let title = || self.facts.title(context);

        match self.lost {
            Lost::Promise => None,
            Lost::Lock => title().filter(|title| **title == *sdk::LOCK),
            Lost::Generator => own.routine.is_coroutine.then(|| title().unwrap_or_else(|| CLOSURE.into())),
        }
    }

    fn keeps(&self, row: &str) -> bool {
        sdk::method(row).is_some()
    }

    fn drops(&self, row: &str) -> bool {
        drops_results(row)
    }
}
