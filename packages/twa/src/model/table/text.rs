use super::value::{Field, boolean, record, sequence, set, text};
use super::{Certainty, Row, Table};
use crate::model::code::{Act, Ending, MAIN, StepId, TaskId, TaskKind, end};
use crate::model::tree::{ErrorId, ErrorKind, Mode, ScopeId};
use std::collections::BTreeSet;

pub const MODULE: &str = "Table";

pub fn module(table: &Table) -> String {
    let steps = sequence(table.rows.iter().map(|row| table.step(row)));
    let tasks = sequence((0..table.code.tasks.len()).map(|task| table.task(task)));
    let operations = sequence((0..table.operations.uses.len()).map(|used| table.operation(used)));
    let closed = set(table.memory.gates());
    format!(
        "---- MODULE {MODULE} ----\n\
         EXTENDS Workflow\n\
         TheSteps == {steps}\n\
         TheTasks == {tasks}\n\
         TheOperations == {operations}\n\
         TheClosed == {closed}\n\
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
         Closed <- TheClosed\n\
         Conditions = {}\n\
         Largest = {largest}\n\
         IsCertain = {}\n\
         INVARIANTS {}\n",
        table.memory.conditions(),
        boolean(table.certainty == Certainty::Certain),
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
            ("signal", boolean(self.code.is_of_signal(task))),
            ("root", (self.code.tasks[task].root + 1).to_string()),
            ("abandoned", boolean(self.is_abandoned(task))),
            ("detached", boolean(self.code.tasks[task].is_detached())),
            ("reaction", boolean(self.code.tasks[task].is_reaction())),
            ("parent", parent.to_string()),
            ("before", before.to_string()),
            ("entries", set(&self.entries[task])),
            ("operations", set(self.operations.started_by(task))),
        ])
    }

    pub fn is_abandoned(&self, task: TaskId) -> bool {
        match self.code.tasks[task].kind {
            TaskKind::Handler { handler, .. } => self.code.workflow.handlers[handler].is_abandoned,
            _ => false,
        }
    }

    fn operation(&self, used: usize) -> String {
        let used = &self.operations.uses[used];
        let success = if used.is_raced { "done" } else { "ok" };
        let error = used.error.map(name_of);
        let outcomes = [success.to_string()].into_iter().chain(error);
        let outcomes = outcomes.filter(|_| used.is_waited);
        record(&[
            ("matters", boolean(used.matters)),
            ("counted", boolean(used.is_waited)),
            ("outcomes", set(outcomes.map(|outcome| text(&outcome)))),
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
            let raises = raises.collect::<Vec<_>>();
            let raises = raises
                .iter()
                .map(|(kind, rows)| (kind.as_str(), rows.clone()));
            fields.push(("raises", record(&raises.collect::<Vec<_>>())));
        }
        record(&fields)
    }

    fn exits(&self, row: &Row, act: &Act) -> BTreeSet<usize> {
        let exits = row.ways.iter().flatten().copied();
        match (act, self.certainty) {
            (Act::WaitForUnknown, Certainty::Certain) => BTreeSet::new(),
            (Act::WaitForUnknown, Certainty::Possible) => {
                let errors = row.raises.iter();
                let errors = errors.filter(|(kind, _)| **kind != ErrorKind::Cancel);
                exits
                    .chain(errors.flat_map(|(_, rows)| rows).copied())
                    .collect()
            }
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
            Act::End(ending) => ("end", vec![("result", text(&result_of(*ending)))]),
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
                    ("mode", text(name_of_mode(*mode))),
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
                    ("reads", set(self.memory.gate(step))),
                    ("sees", set(self.memory.names(names))),
                    (
                        "closes",
                        set(self.operations.numbers(root, timer.as_slice())),
                    ),
                    ("timed", boolean(timer.is_some())),
                    ("over", boolean(self.can_end_without_a_wait(step))),
                ];
                ("until", fields)
            }
            Act::WaitForUnknown => (
                "until",
                vec![
                    ("reads", set([0; 0])),
                    ("sees", set([0; 0])),
                    ("closes", set([0; 0])),
                    ("timed", boolean(false)),
                    ("over", boolean(self.can_end_without_a_wait(step))),
                ],
            ),
            Act::WaitForHandlers => ("handlers", vec![]),
            Act::Fork(scope) => ("fork", task(*scope)),
            Act::Look(scope) => ("look", task(*scope)),
            Act::Join(scope) => {
                let over = boolean(self.can_end_without_a_wait(step));
                ("join", [task(*scope), vec![("over", over)]].concat())
            }
            Act::Cancel(scope) => ("cancel", task(*scope)),
            Act::Choose(condition) => {
                let number = self.memory.condition(&condition.key).unwrap_or(0);
                let fields = vec![
                    ("condition", number.to_string()),
                    ("reads", set(self.memory.names(&condition.names))),
                ];
                ("choose", fields)
            }
            Act::Write(names) | Act::Learn(names) => {
                let changes = self.memory.conditions_with(self.code, names);
                let numbers = self.memory.names(names);
                let is_new = matches!(act, Act::Learn(_));
                let (mut learns, writes) = if is_new {
                    (numbers, BTreeSet::new())
                } else {
                    (BTreeSet::new(), numbers)
                };
                learns.extend(self.memory.opened_by(step));
                let fields = vec![
                    ("writes", set(writes)),
                    ("learns", set(learns)),
                    ("changes", set(changes)),
                ];
                ("write", fields)
            }
            Act::Pass | Act::Return | Act::Throw | Act::ContinueAsNew => ("pass", vec![]),
        }
    }
}

fn result_of(ending: Ending) -> String {
    match ending {
        Ending::Completed => "completed".to_string(),
        Ending::Raised(kind) => name_of(kind),
    }
}

fn name_of_mode(mode: Mode) -> &'static str {
    match mode {
        Mode::All => "all",
        Mode::Any(_) => "any",
        Mode::First => "first",
    }
}

pub fn name_of(kind: ErrorKind) -> String {
    match kind {
        ErrorKind::Cancel => "cancel".to_string(),
        ErrorKind::Error(ErrorId(error)) => format!("error{error}"),
    }
}
