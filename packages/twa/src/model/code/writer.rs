use super::exits::LoopExit;
use super::inside::{CopyId, Frame, FrameId, FrameKind, Guard, GuardId, Inside};
use super::jumps::{Jump, Landing};
use super::{Act, Code, Ending, MAIN, Step, StepId, Task, TaskId, TaskKind};
use crate::model::tree::{
    Action, Block, ErrorId, ErrorKind, HandlerKind, Mode, Node, OperationId, OperationKind, Place,
    ScopeId, ScopeKind, Workflow,
};
use std::collections::{BTreeMap, HashMap};

pub const IDLE: StepId = 0;

pub struct Writer<'w> {
    pub code: Code<'w>,
    pub frames: Vec<Frame>,
    pub guards: Vec<Guard<'w>>,
    pub copies: Vec<Option<CopyId>>,
    pub jumps: Vec<Jump>,
    pub landings: Vec<Landing>,
    pub catches: HashMap<(GuardId, ErrorKind), StepId>,
    pub finals: HashMap<(GuardId, StepId, bool), StepId>,
    failed_handlers: HashMap<(TaskId, ErrorKind), StepId>,
}

impl<'w> Writer<'w> {
    pub fn new(workflow: &'w Workflow) -> Self {
        let mut writer = Self {
            code: Code {
                workflow,
                steps: vec![],
                tasks: vec![],
            },
            frames: vec![],
            guards: vec![],
            copies: vec![],
            jumps: vec![],
            landings: vec![],
            catches: HashMap::new(),
            finals: HashMap::new(),
            failed_handlers: HashMap::new(),
        };
        let ends = writer.code.endings().map(Act::End).collect::<Vec<_>>();
        for act in [Act::Idle].into_iter().chain(ends) {
            writer.add(MAIN, workflow.place, act, vec![]);
        }
        writer
    }

    pub fn write_all(mut self) -> Code<'w> {
        let workflow = self.code.workflow;
        self.write_task(TaskKind::Main, &workflow.body);
        for (handler, node) in workflow.handlers.iter().enumerate() {
            for message in 0..node.messages {
                self.write_task(TaskKind::Handler { handler, message }, &node.body);
            }
        }
        self.land_all();
        self.code
    }

    fn write_task(&mut self, kind: TaskKind, body: &'w Block) {
        let task = self.code.tasks.len();
        let root = match kind {
            TaskKind::Main | TaskKind::Handler { .. } => task,
            TaskKind::Scope { parent, .. } => self.code.tasks[parent].root,
        };
        self.code.tasks.push(Task {
            kind,
            root,
            entry: IDLE,
        });
        let inside = Inside {
            task,
            frame: None,
            copy: self.copy(None),
            caught: ErrorKind::Cancel,
            is_cleanup: false,
        };
        let entry = self.write_block(body, end(Ending::Completed), inside);
        self.code.tasks[task].entry = entry;
    }

    pub fn write_block(&mut self, block: &'w Block, next: StepId, inside: Inside) -> StepId {
        let nodes = block.iter().rev();
        nodes.fold(next, |next, node| self.write(node, next, inside))
    }

    fn write(&mut self, node: &'w Node, next: StepId, inside: Inside) -> StepId {
        let Node { place, action } = node;
        let (place, task) = (*place, inside.task);
        match action {
            Action::Start(operation) => {
                let act = Act::Start {
                    operation: *operation,
                    is_cleanup: inside.is_cleanup && !self.is_timer(*operation),
                };
                let step = self.add(task, place, act, vec![next]);
                self.raises(step, &[ErrorKind::Cancel], inside)
            }
            Action::Wait(mode, operations) => {
                let act = Act::Wait(*mode, operations.clone());
                let step = self.add(task, place, act, vec![next]);
                let errors = operations
                    .iter()
                    .map(|operation| self.code.workflow.operations[operation.0].error);
                let errors: Vec<_> = errors.map(ErrorKind::Error).collect();
                for error in [ErrorKind::Cancel].into_iter().chain(errors) {
                    let raised = match mode {
                        Mode::Any(own) => ErrorKind::Error(*own),
                        Mode::All | Mode::First => error,
                    };
                    let target = self.raise(raised, inside);
                    self.code.steps[step].raises.insert(error, target);
                }
                step
            }
            Action::WaitUntil { names, timer } => {
                let act = Act::Until {
                    names: names.clone(),
                    timer: *timer,
                };
                let step = self.add(task, place, act, vec![next]);
                self.raises(step, &[ErrorKind::Cancel], inside)
            }
            Action::WaitForHandlers => {
                let step = self.add(task, place, Act::WaitForHandlers, vec![next]);
                self.raises(step, &[ErrorKind::Cancel], inside)
            }
            Action::WaitForUnknown => {
                let step = self.add(task, place, Act::WaitForUnknown, vec![next]);
                let kinds = self.code.kinds().collect::<Vec<_>>();
                self.raises(step, &kinds, inside)
            }
            Action::WaitForScope(scope) => {
                let join = self.add(task, place, Act::Join(*scope), vec![next]);
                let kinds = self.code.kinds().collect::<Vec<_>>();
                let join = self.raises(join, &kinds, inside);
                let look = self.add(task, place, Act::Look(*scope), vec![join]);
                self.raises(look, &[ErrorKind::Cancel], inside)
            }
            Action::Fork { scope, kind, body } => {
                self.write_scope(*scope, *kind, body, task);
                self.add(task, place, Act::Fork(*scope), vec![next])
            }
            Action::CancelScope(scope) => self.add(task, place, Act::Cancel(*scope), vec![next]),
            Action::Choice {
                condition,
                branches,
            } => {
                let ways = branches.iter();
                let ways = ways.map(|branch| self.write_block(branch, next, inside));
                let ways = ways.collect();
                self.add(task, place, Act::Choose(condition.clone()), ways)
            }
            Action::Loop(body) => {
                let again = self.add(task, place, Act::Pass, vec![]);
                let body = self.write_loop(body, again, next, inside);
                self.code.steps[again].to = vec![body];
                again
            }
            Action::Each { condition, body } => {
                let again = self.add(task, place, Act::Pass, vec![]);
                let body = self.write_loop(body, again, next, inside);
                self.code.steps[again].to = vec![body, next];
                self.add(
                    task,
                    place,
                    Act::Choose(condition.clone()),
                    vec![body, next],
                )
            }
            Action::Break(loops) => {
                let target = self.leave_loop(LoopExit::Break, *loops, inside);
                self.add(task, place, Act::Pass, vec![target])
            }
            Action::Continue(loops) => {
                let target = self.leave_loop(LoopExit::Continue, *loops, inside);
                self.add(task, place, Act::Pass, vec![target])
            }
            Action::Label(label) => {
                let step = self.add(task, place, Act::Pass, vec![next]);
                self.landings.push(Landing {
                    label: *label,
                    step,
                    inside,
                });
                step
            }
            Action::Jump(label) => {
                let step = self.add(task, place, Act::Pass, vec![]);
                self.jumps.push(Jump {
                    label: *label,
                    step,
                    inside,
                });
                step
            }
            Action::Return => {
                let target = self.leave_body(inside);
                self.add(task, place, Act::Return, vec![target])
            }
            Action::ContinueAsNew => {
                let act = if task == MAIN {
                    Act::ContinueAsNew
                } else {
                    Act::Finish(Ending::Completed)
                };
                self.add(task, place, act, vec![end(Ending::Completed)])
            }
            Action::Throw(kind) => {
                let target = self.raise(*kind, inside);
                self.add(task, place, Act::Throw, vec![target])
            }
            Action::ThrowAgain => {
                let target = self.raise(inside.caught, inside);
                self.add(task, place, Act::Throw, vec![target])
            }
            Action::Try(node) => {
                self.guards.push(Guard {
                    node,
                    after: next,
                    outside: inside,
                });
                let guard = self.guards.len() - 1;
                let after = self.finally(guard, next, inside.is_cleanup);
                let frame = Some(self.enter(FrameKind::TryBody(guard), inside));
                self.write_block(&node.body, after, Inside { frame, ..inside })
            }
            Action::Write(names) => self.add(task, place, Act::Write(names.clone()), vec![next]),
            Action::Learn(names) => self.add(task, place, Act::Learn(names.clone()), vec![next]),
        }
    }

    fn write_loop(
        &mut self,
        body: &'w Block,
        again: StepId,
        after: StepId,
        inside: Inside,
    ) -> StepId {
        let frame = Some(self.enter(FrameKind::Loop { again, after }, inside));
        self.write_block(body, again, Inside { frame, ..inside })
    }

    fn write_scope(&mut self, scope: ScopeId, kind: ScopeKind, body: &'w Block, parent: TaskId) {
        let root = self.code.tasks[parent].root;
        let mut tasks = self.code.tasks.iter();
        if !tasks.any(|task| task.root == root && task.is_scope(scope)) {
            let kind = TaskKind::Scope {
                scope,
                parent,
                kind,
            };
            self.write_task(kind, body);
        }
    }

    pub fn end_with(&mut self, kind: ErrorKind, task: TaskId) -> StepId {
        let TaskKind::Handler { handler, .. } = self.code.tasks[task].kind else {
            return end(Ending::Raised(kind));
        };
        let handler = &self.code.workflow.handlers[handler];
        let completed = end(Ending::Completed);
        match handler.kind {
            HandlerKind::Update => completed,
            HandlerKind::Signal => {
                if let Some(step) = self.failed_handlers.get(&(task, kind)) {
                    return *step;
                }
                let act = Act::Finish(Ending::Raised(kind));
                let step = self.add(task, handler.place, act, vec![completed]);
                self.failed_handlers.insert((task, kind), step);
                step
            }
        }
    }

    pub fn copy(&mut self, outer: Option<CopyId>) -> CopyId {
        self.copies.push(outer);
        self.copies.len() - 1
    }

    pub fn enter(&mut self, kind: FrameKind, outside: Inside) -> FrameId {
        self.frames.push(Frame { kind, outside });
        self.frames.len() - 1
    }

    fn raises(&mut self, step: StepId, kinds: &[ErrorKind], inside: Inside) -> StepId {
        let raises = kinds.iter().map(|kind| (*kind, self.raise(*kind, inside)));
        self.code.steps[step].raises = raises.collect();
        step
    }

    fn add(&mut self, task: TaskId, place: Place, act: Act, to: Vec<StepId>) -> StepId {
        self.code.steps.push(Step {
            task,
            place,
            act,
            to,
            raises: BTreeMap::new(),
        });
        self.code.steps.len() - 1
    }

    fn is_timer(&self, operation: OperationId) -> bool {
        self.code.workflow.operations[operation.0].kind == OperationKind::Timer
    }
}

pub fn end(ending: Ending) -> StepId {
    match ending {
        Ending::Completed => 1,
        Ending::Raised(ErrorKind::Cancel) => 2,
        Ending::Raised(ErrorKind::Error(ErrorId(error))) => 3 + error,
    }
}
