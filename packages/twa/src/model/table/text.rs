use super::value::{Field, boolean, record, sequence, set, text};
use super::{Certainty, Row, Table};
use crate::model::code::{Act, Ending, MAIN, StepId, TaskId, TaskKind, end};
use crate::model::tree::{ErrorKind, Mode, ScopeId};
use std::collections::BTreeSet;

pub const MODULE: &str = "Table";

pub fn module(table: &Table) -> String {
    let steps = sequence(table.rows.iter().map(|row| table.step(row)));
    let tasks = sequence((0..table.code.tasks.len()).map(|task| table.task(task)));
    let operations = sequence((0..table.operations.uses.len()).map(|used| table.operation(used)));
    format!(
        "---- MODULE {MODULE} ----\n\
         EXTENDS Workflow\n\
         TheSteps == {steps}\n\
         TheTasks == {tasks}\n\
         TheOperations == {operations}\n\
         ====\n",
    )
}

pub fn configuration(table: &Table, invariants: &[&str], largest: usize) -> String {
    format!(
        "SPECIFICATION Spec\n\
         CONSTANTS\n\
         Steps <- TheSteps\n\
         Tasks <- TheTasks\n\
         Operations <- TheOperations\n\
         Conditions = {}\n\
         Largest = {largest}\n\
         INVARIANTS {}\n",
        table.memory.conditions(),
        invariants.join(" "),
    )
}

impl Table<'_> {
    fn task(&self, task: TaskId) -> String {
        let (parent, before) = match self.code.tasks[task].kind {
            TaskKind::Main | TaskKind::Handler { message: 0, .. } => (0, MAIN + 1),
            TaskKind::Handler { .. } => (0, task),
            TaskKind::Scope { parent, .. } => (parent + 1, MAIN + 1),
        };
        record(&[
            ("handler", boolean(self.code.tasks[task].is_handler())),
            ("detached", boolean(self.code.tasks[task].is_detached())),
            ("parent", parent.to_string()),
            ("before", before.to_string()),
            ("entries", set(&self.entries[task])),
            ("operations", set(self.operations.started_by(task))),
        ])
    }

    fn operation(&self, used: usize) -> String {
        let used = &self.operations.uses[used];
        let success = if used.is_raced { "done" } else { "ok" };
        let outcomes: &[&str] = match (used.is_waited, used.matters) {
            (false, _) => &[],
            (true, false) => &[success],
            (true, true) => &[success, "failure"],
        };
        record(&[
            ("matters", boolean(used.matters)),
            ("counted", boolean(used.is_waited)),
            (
                "outcomes",
                set(outcomes.iter().map(|outcome| text(outcome))),
            ),
        ])
    }

    fn step(&self, row: &Row) -> String {
        let act = &self.code.steps[row.step].act;
        let (op, mut fields) = self.act(row.step, act);
        fields.insert(0, ("op", text(op)));
        match act {
            Act::Choose(_) => fields.push(("ways", sequence(row.ways.iter().map(set)))),
            Act::Idle | Act::End(_) => {}
            _ => fields.push(("to", set(self.exits(row, act)))),
        }
        if !row.raises.is_empty() {
            let raises = row.raises.iter();
            let raises = raises.map(|(kind, rows)| (name_of(*kind), set(rows)));
            fields.push(("raises", record(&raises.collect::<Vec<_>>())));
        }
        record(&fields)
    }

    fn exits(&self, row: &Row, act: &Act) -> BTreeSet<usize> {
        let exits = row.ways.iter().flatten().copied();
        match (act, self.certainty) {
            (Act::WaitForUnknown, Certainty::Certain) => BTreeSet::new(),
            (Act::WaitForUnknown, Certainty::Possible) => exits
                .chain(row.raises[&ErrorKind::Failure].clone())
                .collect(),
            _ => exits.collect(),
        }
    }

    fn act(&self, step: StepId, act: &Act) -> (&'static str, Vec<Field>) {
        let root = self.code.root_of(step);
        let task = |scope: ScopeId| {
            let task = self.task_of(step, scope).map_or(0, |task| task + 1);
            vec![("task", task.to_string())]
        };
        match act {
            Act::Idle => ("idle", vec![]),
            Act::End(ending) => ("end", vec![("result", text(result_of(*ending)))]),
            Act::Finish(ending) => {
                let end = self.numbers[&end(*ending)];
                ("finish", vec![("end", end.to_string())])
            }
            Act::Start {
                operation,
                is_cleanup,
            } => {
                let number = self.operations.number(root, *operation).unwrap_or(0);
                let fields = vec![
                    ("operation", number.to_string()),
                    ("cleans", boolean(*is_cleanup)),
                ];
                ("start", fields)
            }
            Act::Wait(mode, _) => {
                let again = self.operations.waited_again(self.code, &self.reached, step);
                let fields = vec![
                    ("all", boolean(*mode == Mode::All)),
                    (
                        "operations",
                        set(self.operations.waited_by(self.code, step)),
                    ),
                    ("again", set(again)),
                ];
                ("wait", fields)
            }
            Act::Until { names, timer } => {
                let fields = vec![
                    ("reads", set(self.memory.names(names))),
                    (
                        "closes",
                        set(self.operations.numbers(root, timer.as_slice())),
                    ),
                ];
                ("until", fields)
            }
            Act::WaitForUnknown => (
                "until",
                vec![("reads", set([0; 0])), ("closes", set([0; 0]))],
            ),
            Act::WaitForHandlers => ("handlers", vec![]),
            Act::Fork(scope) => ("fork", task(*scope)),
            Act::Look(scope) => ("look", task(*scope)),
            Act::Join(scope) => ("join", task(*scope)),
            Act::Cancel(scope) => ("cancel", task(*scope)),
            Act::Choose(condition) => {
                let number = self.memory.condition(&condition.key).unwrap_or(0);
                let fields = vec![
                    ("condition", number.to_string()),
                    ("reads", set(self.memory.names(&condition.names))),
                ];
                ("choose", fields)
            }
            Act::Write(names) => {
                let changes = self.memory.conditions_with(self.code, names);
                let fields = vec![
                    ("writes", set(self.memory.names(names))),
                    ("changes", set(changes)),
                ];
                ("write", fields)
            }
            Act::Pass | Act::Return | Act::Throw | Act::ContinueAsNew => ("pass", vec![]),
        }
    }
}

fn result_of(ending: Ending) -> &'static str {
    match ending {
        Ending::Completed => "completed",
        Ending::Raised(kind) => name_of(kind),
    }
}

fn name_of(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::Failure => "failure",
        ErrorKind::Cancel => "cancel",
        ErrorKind::Own => "own",
    }
}
