use super::inside::{Frame, FrameKind, Guard, GuardId, Inside};
use super::writer::{Writer, end};
use super::{Ending, StepId};
use crate::model::tree::ErrorKind;
use std::iter::successors;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LoopExit {
    Break,
    Continue,
}

impl Writer<'_> {
    pub fn raise(&mut self, kind: ErrorKind, inside: Inside) -> StepId {
        let Some(frame) = inside.frame else {
            return self.end_with(kind, inside.task);
        };
        let Frame {
            kind: frame,
            outside,
        } = self.frames[frame];
        match frame {
            FrameKind::Loop { .. } => self.raise(kind, outside),
            FrameKind::TryBody(guard) => {
                let mut catches = self.guards[guard].node.catches.iter();
                match catches.position(|catch| catch.kinds.contains(&kind)) {
                    Some(catch) => self.catch(guard, catch, kind),
                    None => self.raise_through(guard, kind),
                }
            }
            FrameKind::CatchBody(guard) => self.raise_through(guard, kind),
        }
    }

    fn raise_through(&mut self, guard: GuardId, kind: ErrorKind) -> StepId {
        let outside = self.guards[guard].outside;
        let next = self.raise(kind, outside);
        let is_cleanup = kind == ErrorKind::Cancel || outside.is_cleanup;
        self.finally(guard, next, is_cleanup)
    }

    fn catch(&mut self, guard: GuardId, catch: usize, kind: ErrorKind) -> StepId {
        if let Some(step) = self.catches.get(&(guard, kind)) {
            return *step;
        }
        let Guard {
            node,
            after,
            outside,
        } = self.guards[guard];
        let after = self.finally(guard, after, outside.is_cleanup);
        let inside = Inside {
            frame: Some(self.enter(FrameKind::CatchBody(guard), outside)),
            copy: self.copy(Some(outside.copy)),
            caught: kind,
            is_cleanup: kind == ErrorKind::Cancel || outside.is_cleanup,
            ..outside
        };
        let step = self.write_block(&node.catches[catch].body, after, inside);
        self.catches.insert((guard, kind), step);
        step
    }

    pub fn finally(&mut self, guard: GuardId, next: StepId, is_cleanup: bool) -> StepId {
        let Guard { node, outside, .. } = self.guards[guard];
        if node.finally.is_empty() {
            return next;
        }
        let key = (guard, next, is_cleanup);
        if let Some(step) = self.finals.get(&key) {
            return *step;
        }
        let inside = Inside {
            copy: self.copy(Some(outside.copy)),
            is_cleanup,
            ..outside
        };
        let step = self.write_block(&node.finally, next, inside);
        self.finals.insert(key, step);
        step
    }

    pub fn leave_body(&mut self, inside: Inside) -> StepId {
        let guards = self.guards_around(inside);
        self.leave(&guards, end(Ending::Completed))
    }

    pub fn leave_loop(&mut self, exit: LoopExit, loops: usize, inside: Inside) -> StepId {
        let mut loops_left = loops;
        let mut guards = vec![];
        for frame in self.around(inside) {
            match frame.kind {
                FrameKind::Loop { again, after } if loops_left <= 1 => {
                    let target = if exit == LoopExit::Break {
                        after
                    } else {
                        again
                    };
                    return self.leave(&guards, target);
                }
                FrameKind::Loop { .. } => loops_left -= 1,
                FrameKind::TryBody(guard) | FrameKind::CatchBody(guard) => guards.push(guard),
            }
        }
        self.leave_body(inside)
    }

    pub fn leave(&mut self, guards: &[GuardId], target: StepId) -> StepId {
        guards.iter().rev().fold(target, |next, guard| {
            let is_cleanup = self.guards[*guard].outside.is_cleanup;
            self.finally(*guard, next, is_cleanup)
        })
    }

    pub fn guards_around(&self, inside: Inside) -> Vec<GuardId> {
        let frames = self.around(inside).into_iter();
        frames.filter_map(|frame| frame.guard()).collect()
    }

    fn around(&self, inside: Inside) -> Vec<Frame> {
        let outer = |frame: &usize| self.frames[*frame].outside.frame;
        let frames = successors(inside.frame, outer);
        frames.map(|frame| self.frames[frame]).collect()
    }
}
