use super::work::Node;
use super::{Action, ContextId, Domain, Flow, Point, Way, Work};
use crate::graph::{BlockId, End};
use std::rc::Rc;

pub struct Solver<D: Domain> {
    pub domain: D,
    pub work: Work<D::Fact>,
    frames: Vec<Option<Frame<D>>>,
    visits: u64,
}

struct Frame<D: Domain> {
    flow: Rc<Flow<D::Late>>,
    entries: Vec<Option<D::State>>,
    visits: u64,
}

impl<D: Domain> Solver<D> {
    pub fn new(domain: D, work: Work<D::Fact>) -> Self {
        Self { domain, work, frames: vec![], visits: 0 }
    }

    pub fn run(&mut self, limit: Option<u64>) -> bool {
        loop {
            while let Some(context) = self.work.starts.pop_first() {
                self.start(context);
            }
            if limit.is_some_and(|limit| self.visits >= limit) {
                return false;
            }
            let Some(node) = self.work.pop() else {
                self.finish();
                if self.is_done() {
                    return true;
                }
                continue;
            };
            self.visits += 1;
            self.block(node);
        }
    }

    pub fn visits(&self) -> impl Iterator<Item = (ContextId, u64)> {
        self.frames.iter().enumerate().filter_map(|(index, frame)| Some((context(index), frame.as_ref()?.visits)))
    }

    pub fn repeat(&mut self) {
        for (context, block) in self.reached() {
            self.block(Node { context, rank: 0, block });
        }
        self.finish();
    }

    fn finish(&mut self) {
        self.work.current = None;
        self.domain.finish(&mut self.work);
    }

    pub fn is_done(&self) -> bool {
        self.work.is_empty()
    }

    pub fn reached(&self) -> Vec<(ContextId, BlockId)> {
        let contexts = self.frames.iter().enumerate().filter_map(|(index, frame)| Some((index, frame.as_ref()?)));

        contexts
            .flat_map(|(index, frame)| (0..frame.entries.len()).filter(|block| frame.entries[*block].is_some()).map(move |block| (context(index), block)))
            .collect()
    }

    fn start(&mut self, context: ContextId) {
        let index = context.0 as usize;
        if self.frames.len() <= index {
            self.frames.resize_with(index + 1, || None);
        }
        let flow = match &self.frames[index] {
            Some(frame) => frame.flow.clone(),
            None => {
                let flow = self.domain.flow(context);
                self.frames[index] = Some(Frame { entries: flow.routine.blocks.iter().map(|_| None).collect(), flow: flow.clone(), visits: 0 });

                flow
            }
        };
        self.work.current = None;
        let state = self.domain.entry(Point { context, flow: &flow, block: 0, step: 0, line: 0 }, &mut self.work);
        self.arrive(context, &flow, 0, state);
    }

    fn block(&mut self, node: Node) {
        let Node { context, block, .. } = node;
        let Some(frame) = &mut self.frames[context.0 as usize] else { return };
        frame.visits += 1;
        let Some(mut state) = frame.entries[block].clone() else { return };
        let flow = frame.flow.clone();
        let body = &flow.routine.blocks[block];
        self.work.current = Some(node);
        let steps = flow.forms[block].iter().map(Action::Step).chain([Action::End(&body.end)]);
        for (step, action) in steps.enumerate() {
            let line = body.steps.get(step).map_or(body.line, |step| step.line);
            let at = Point { context, flow: &flow, block, step, line };
            let outcome = self.domain.step(at, action, &mut state, &mut self.work);
            if let Some(raised) = &outcome.raised {
                self.leave(at, Way::Error, body.handler, raised);
            }
            if matches!(action, Action::End(End::Suspend { .. })) && body.abandon.is_some() {
                self.leave(at, Way::Abandon, body.abandon, &state);
            }
            if !outcome.continues {
                return;
            }
        }
        let at = Point { context, flow: &flow, block, step: body.steps.len(), line: body.line };
        match &body.end {
            End::Jump(next) => self.leave(at, Way::Jump, Some(*next), &state),
            End::Branch { then, otherwise, .. } => {
                self.leave(at, Way::Then, Some(*then), &state);
                self.leave(at, Way::Otherwise, Some(*otherwise), &state);
            }
            End::Suspend { next, .. } => self.leave(at, Way::Resume, Some(*next), &state),
            End::Return(_) => self.leave(at, Way::Return, None, &state),
            End::Throw(_) | End::Exit(_) => {}
        }
    }

    fn leave(&mut self, at: Point<'_, D::Late>, way: Way, target: Option<BlockId>, state: &D::State) {
        if let (Some(state), Some(target)) = (self.domain.edge(at, way, target, state, &mut self.work), target) {
            self.arrive(at.context, at.flow, target, state);
        }
    }

    fn arrive(&mut self, context: ContextId, flow: &Flow<D::Late>, block: BlockId, state: D::State) {
        let Some(frame) = &mut self.frames[context.0 as usize] else { return };
        let has_changed = match &mut frame.entries[block] {
            Some(own) => self.domain.join(own, &state, &mut self.work),
            entry => {
                *entry = Some(state);

                true
            }
        };
        if has_changed {
            self.work.push(Node { context, rank: flow.ranks[block], block });
        }
    }
}

fn context(index: usize) -> ContextId {
    ContextId(u32::try_from(index).expect("fewer than 2^32 contexts"))
}
