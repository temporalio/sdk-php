use crate::model::code::{Act, Ending, StepId, TaskId, end};
use crate::model::run::State;
use crate::model::table::Table;
use crate::model::tree::{ErrorKind, Mode};
use std::collections::BTreeSet;

pub fn silent_way(table: &Table, task: TaskId, before: &State, after: &State) -> Vec<StepId> {
    let step = table.step_of(before.at[task]);
    let to = table.step_of(after.at[task]);
    table.silent_way(task, &exits(table, task, step, before), to)
}

fn exits(table: &Table, task: TaskId, step: StepId, before: &State) -> Vec<StepId> {
    let step_of_code = &table.code.steps[step];
    let kinds = raised(table, task, step, before);
    if kinds.is_empty() {
        return step_of_code.to.clone();
    }
    let raises = kinds
        .iter()
        .filter_map(|kind| step_of_code.raises.get(kind));
    raises.copied().collect()
}

fn raised(table: &Table, task: TaskId, step: StepId, before: &State) -> BTreeSet<ErrorKind> {
    let is_cancelled = |task: TaskId| before.cancelled.contains(&(task + 1));
    let cancel = |is_raised: bool| is_raised.then_some(ErrorKind::Cancel).into_iter().collect();
    match &table.code.steps[step].act {
        Act::Start { .. } => cancel(is_cancelled(task)),
        Act::Until { .. } | Act::WaitForUnknown | Act::WaitForHandlers => {
            cancel(before.interrupted.contains(&(task + 1)))
        }
        Act::Look(scope) => cancel(table.task_of(step, *scope).is_some_and(is_cancelled)),
        Act::Join(scope) => {
            let scope = table.task_of(step, *scope);
            let end_of_scope = scope.map(|scope| table.step_of(before.at[scope]));
            let kinds = [ErrorKind::Failure, ErrorKind::Cancel, ErrorKind::Own];
            let kinds = kinds.into_iter();
            kinds
                .filter(|kind| end_of_scope == Some(end(Ending::Raised(*kind))))
                .collect()
        }
        Act::Wait(mode, _) => {
            let waited = table.operations.waited_by(table.code, step);
            if *mode == Mode::Any && waited.iter().any(|number| before.done[number - 1]) {
                return BTreeSet::new();
            }
            let kinds = waited
                .iter()
                .map(|number| before.failed[number - 1].as_str());
            let kinds = kinds.filter_map(|kind| match kind {
                "failure" => Some(ErrorKind::Failure),
                "cancel" => Some(ErrorKind::Cancel),
                _ => None,
            });
            kinds.collect()
        }
        _ => BTreeSet::new(),
    }
}
