use super::bring::own_parameter;
use super::origin::FOREIGN_VALUE;
use super::{CallId, Cause, FunctionId, Graph, Link, Mark, Marks, Reason};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Called {
    Function {
        function: FunctionId,
        choices: usize,
    },
    NotKnown(Reason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub call: CallId,
    pub called: Called,
}

pub fn path(graph: &Graph, marks: &Marks, function: FunctionId) -> Vec<Step> {
    let red = Link {
        function,
        mark: Mark::Red,
    };
    steps_of(graph, marks, marks.cause(red))
}

pub fn path_along(graph: &Graph, marks: &Marks, way: &[Cause]) -> Vec<Step> {
    let mut path = Path {
        graph,
        marks,
        steps: vec![],
    };
    if let Some((last, before)) = way.split_last() {
        before.iter().for_each(|cause| path.arrive(*cause));
        path.follow(Some(*last), None);
    }
    path.steps
}

pub fn path_through(graph: &Graph, marks: &Marks, causes: &[Cause]) -> Vec<Step> {
    let causes = causes.iter().copied();
    let nearest =
        causes.min_by_key(|cause| (cause.red_function().is_none(), marks.steps_through(*cause)));
    steps_of(graph, marks, nearest)
}

fn steps_of(graph: &Graph, marks: &Marks, cause: Option<Cause>) -> Vec<Step> {
    let mut path = Path {
        graph,
        marks,
        steps: vec![],
    };
    path.follow(cause, None);
    path.steps
}

struct Path<'g> {
    graph: &'g Graph,
    marks: &'g Marks,
    steps: Vec<Step>,
}

impl Path<'_> {
    fn follow(&mut self, cause: Option<Cause>, end: Option<Called>) {
        match cause {
            None | Some(Cause::Infected) => {}
            Some(Cause::Here(call)) => {
                let called = end.unwrap_or_else(|| self.not_known(call));
                self.steps.push(Step { call, called });
            }
            Some(Cause::Called(call, called)) => {
                self.enter(call, called);
                let end = end.or_else(|| self.value_not_known(call, called));
                self.follow(self.marks.cause(called), end);
            }
            Some(cause @ Cause::Given { given, .. }) => {
                self.arrive(cause);
                self.follow(self.marks.cause(given), end);
            }
        }
    }

    fn arrive(&mut self, cause: Cause) {
        match cause {
            Cause::Infected | Cause::Here(_) => {}
            Cause::Called(call, called) => self.enter(call, called),
            Cause::Given {
                call,
                called,
                given,
            } => {
                self.enter(call, called);
                let last = self.given(call, called, given);
                self.follow(self.marks.cause(called), Some(last));
            }
        }
    }

    fn enter(&mut self, call: CallId, called: Link) {
        let choices = self.graph.call(call).target.functions.len();
        self.steps.push(Step {
            call,
            called: Called::Function {
                function: called.function,
                choices,
            },
        });
    }

    fn given(&self, call: CallId, called: Link, given: Link) -> Called {
        let choices = match called.mark {
            Mark::Calls(parameter) => self.graph.call(call).argument(parameter.position),
            Mark::Red | Mark::NotKnown => None,
        }
        .map_or(0, |value| value.functions.len());
        Called::Function {
            function: given.function,
            choices,
        }
    }

    fn not_known(&self, call: CallId) -> Called {
        let reason = self.graph.call(call).target.unknown;
        Called::NotKnown(reason.unwrap_or(FOREIGN_VALUE))
    }

    fn value_not_known(&self, call: CallId, called: Link) -> Option<Called> {
        let parameter = own_parameter(called)?;
        let value = self.graph.call(call).argument(parameter.position);
        let reason = value.and_then(|value| value.unknown);
        Some(Called::NotKnown(reason.unwrap_or(FOREIGN_VALUE)))
    }
}
