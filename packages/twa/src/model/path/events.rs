use super::PathStep;
use super::way::silent_way;
use crate::model::code::{Act, Ending, MAIN, StepId, TaskId, TaskKind};
use crate::model::run::{Moment, State};
use crate::model::table::Table;
use crate::model::tree::{ErrorKind, Handler, HandlerKind, OperationId, OperationKind, Place};

pub struct Events<'t> {
    pub table: &'t Table<'t>,
    pub steps: Vec<PathStep>,
    pub started: Vec<(OperationId, Place)>,
    after_a_scope: Vec<(TaskId, Vec<PathStep>)>,
}

impl<'t> Events<'t> {
    pub fn new(table: &'t Table<'t>) -> Self {
        Self {
            table,
            steps: vec![],
            started: vec![],
            after_a_scope: vec![],
        }
    }

    pub fn begin(&mut self, state: &State) {
        self.enter(MAIN, self.table.code.workflow.place, state);
    }

    pub fn add(&mut self, before: &State, moment: &Moment) {
        let after = &moment.state;
        self.go_on_after_a_scope(before);
        match moment.action.as_deref() {
            Some("Answer" | "AnswerAfterCancel") => self.answer(before, after),
            Some("Cancel") => {
                let step = self.table.step_of(before.at[MAIN]);
                self.push(
                    self.table.code.steps[step].place,
                    "the workflow is cancelled",
                );
            }
            Some("Message") => {
                if let Some(task) = moved(before, after)
                    && let Some(handler) = self.handler(task)
                {
                    self.push(
                        handler.place,
                        format!("the {} {} comes", message(handler), handler.name),
                    );
                    self.enter(task, handler.place, after);
                }
            }
            _ => {
                let turn = before.turn.checked_sub(1);
                if let Some(task) = turn.or_else(|| moved(before, after)) {
                    self.run(task, before, after);
                }
            }
        }
    }

    fn run(&mut self, task: TaskId, before: &State, after: &State) {
        let table = self.table;
        let step = &table.code.steps[table.step_of(before.at[task])];
        let is_cancelled = before.cancelled.contains(&(task + 1));
        let is_interrupted = before.interrupted.contains(&(task + 1));
        match &step.act {
            Act::Start { operation, .. } if is_cancelled => self.refuse(step.place, *operation),
            Act::Start { operation, .. } => {
                self.started.push((*operation, step.place));
                self.push(step.place, format!("starts {}", self.name(*operation)));
            }
            Act::Until { timer: None, .. } if !is_interrupted => {
                self.push(step.place, "the condition is true");
            }
            Act::Until { .. } if !is_interrupted => {
                self.push(step.place, "the condition is true or the time is over");
            }
            Act::WaitForUnknown if !is_interrupted => self.push(step.place, "the wait ends"),
            Act::Cancel(_) => self.push(step.place, "the code cancels the scope"),
            Act::Finish(Ending::Completed) => {
                self.push(step.place, "the workflow continues as new")
            }
            Act::Finish(Ending::Raised(_)) => {
                if let Some(handler) = self.handler(task) {
                    let handler = described(handler);
                    let event = format!("the error of the {handler} ends the workflow");
                    self.push(step.place, event);
                }
                return;
            }
            _ => {}
        }
        let way = silent_way(table, task, before, after);
        let first = self.steps.len();
        self.pass(task, step.place, &way, after);
        if let Act::Fork(_) = step.act
            && let Some(scope) = after.turn.checked_sub(1).filter(|turn| *turn != task)
        {
            let later = self.steps.split_off(first);
            self.after_a_scope.push((scope, later));
        }
    }

    pub fn go_on_after_a_scope(&mut self, state: &State) {
        while let Some((_, later)) = self
            .after_a_scope
            .pop_if(|(scope, _)| state.turn != *scope + 1)
        {
            self.steps.extend(later);
        }
    }

    fn enter(&mut self, task: TaskId, place: Place, state: &State) {
        let entry = self.table.code.tasks[task].entry;
        let to = self.table.step_of(state.at[task]);
        let way = self.table.silent_way(task, &[entry], to);
        self.pass(task, place, &way, state);
    }

    fn pass(&mut self, task: TaskId, from: Place, way: &[StepId], after: &State) {
        let code = self.table.code;
        let mut place = from;
        let mut is_new = false;
        for step in way.iter().map(|step| &code.steps[*step]) {
            match step.act {
                Act::Throw => {
                    self.push(step.place, "the code throws an error");
                    place = step.place;
                }
                Act::Return => place = step.place,
                Act::ContinueAsNew => {
                    self.push(step.place, "the workflow continues as new");
                    is_new = true;
                }
                _ => {}
            }
        }
        let Act::End(ending) = code.steps[self.table.step_of(after.at[task])].act else {
            return;
        };
        match (code.tasks[task].kind, ending) {
            (TaskKind::Main, Ending::Completed) if is_new => {}
            (TaskKind::Main, Ending::Completed) => self.push(place, "the workflow completes"),
            (TaskKind::Main, Ending::Raised(ErrorKind::Cancel)) => {
                self.push(place, "the workflow ends as cancelled");
            }
            (TaskKind::Main, Ending::Raised(_)) => {
                self.push(place, "the workflow fails with this error")
            }
            (TaskKind::Handler { handler, .. }, _) => {
                let handler = &code.workflow.handlers[handler];
                self.push(place, format!("the {} ends", described(handler)));
            }
            (TaskKind::Scope { .. }, _) => {}
        }
    }

    fn answer(&mut self, before: &State, after: &State) {
        let table = self.table;
        let is_answered = |index: &usize| {
            before.open[*index] != after.open[*index]
                || before.failed[*index] != after.failed[*index]
                || before.done[*index] != after.done[*index]
        };
        if let Some(index) = (0..before.open.len()).find(is_answered) {
            let operation = table.operations.uses[index].operation;
            let is_failed = !["no", "cancel"].contains(&after.failed[index].as_str());
            let verb = if is_failed && before.failed[index] != after.failed[index] {
                "fails"
            } else if self.is_timer(operation) {
                "fires"
            } else {
                "completes"
            };
            if let Some(start) = self.last_start(operation) {
                let event = format!("{} {verb}", self.name(operation));
                self.push(self.started[start].1, event);
            }
        }
    }

    pub fn refuse(&mut self, place: Place, operation: OperationId) {
        let event = format!(
            "cannot start {}: the scope is cancelled",
            self.name(operation)
        );
        self.push(place, event);
    }

    pub fn push(&mut self, place: Place, event: impl Into<String>) {
        self.steps.push(PathStep {
            place,
            event: event.into(),
        });
    }

    pub fn handler(&self, task: TaskId) -> Option<&'t Handler> {
        let code = self.table.code;
        match code.tasks[code.tasks[task].root].kind {
            TaskKind::Handler { handler, .. } => Some(&code.workflow.handlers[handler]),
            _ => None,
        }
    }

    pub fn name(&self, operation: OperationId) -> &'t str {
        &self.table.code.workflow.operations[operation.0].name
    }

    pub fn last_start(&self, operation: OperationId) -> Option<usize> {
        let mut started = self.started.iter();
        started.rposition(|(found, _)| *found == operation)
    }

    fn is_timer(&self, operation: OperationId) -> bool {
        self.table.code.workflow.operations[operation.0].kind == OperationKind::Timer
    }
}

pub fn described(handler: &Handler) -> String {
    format!("{} handler {}", message(handler), handler.name)
}

fn message(handler: &Handler) -> &'static str {
    match handler.kind {
        HandlerKind::Signal => "signal",
        HandlerKind::Update => "update",
    }
}

fn moved(before: &State, after: &State) -> Option<TaskId> {
    (0..before.at.len()).find(|task| before.at[*task] != after.at[*task])
}
