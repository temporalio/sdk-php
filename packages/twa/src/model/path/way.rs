use crate::model::code::{Act, Ending, StepId, TaskId, end};
use crate::model::run::State;
use crate::model::table::{Table, name_of};
use crate::model::tree::{ErrorKind, Mode};
use std::collections::BTreeSet;

pub fn silent_way(table: &Table, task: TaskId, before: &State, after: &State) -> Vec<StepId> {
    let step = table.step_of(before.at[task]);
    let to = table.step_of(after.at[task]);
    table.silent_way(task, &exits(table, task, step, before), to)
}

fn exits(table: &Table, task: TaskId, step: StepId, before: &State) -> Vec<StepId> {
    let step_of_code = &table.code.steps[step];
    if is_empty_race(table, step, before) {
        let error = step_of_code.raises[&ErrorKind::Cancel];
        return [step_of_code.to.as_slice(), &[error]].concat();
    }
    let kinds = raised(table, task, step, before);
    if kinds.is_empty() {
        return step_of_code.to.clone();
    }
    let others = match step_of_code.act {
        Act::Wait(Mode::First, _) => step_of_code.to.as_slice(),
        _ => &[],
    };
    let raises = kinds
        .iter()
        .filter_map(|kind| step_of_code.raises.get(kind));
    raises.chain(others).copied().collect()
}

fn is_empty_race(table: &Table, step: StepId, before: &State) -> bool {
    let waited = table.operations.waited_by(table.code, step);
    let mut waited = waited.iter().map(|number| number - 1);
    matches!(table.code.steps[step].act, Act::Wait(Mode::Any(_), _))
        && waited.all(|index| !before.done[index] && before.failed[index] == "no")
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
            let kinds = table.code.kinds();
            kinds
                .filter(|kind| end_of_scope == Some(end(Ending::Raised(*kind))))
                .collect()
        }
        Act::Wait(mode, _) => {
            let waited = table.operations.waited_by(table.code, step);
            if matches!(mode, Mode::Any(_)) && waited.iter().any(|number| before.done[number - 1]) {
                return BTreeSet::new();
            }
            let is_raised = |kind: &ErrorKind| {
                let name = name_of(*kind);
                waited
                    .iter()
                    .any(|number| before.failed[number - 1] == name)
            };
            table.code.kinds().filter(is_raised).collect()
        }
        _ => BTreeSet::new(),
    }
}
