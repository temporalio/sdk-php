use super::bring::all;
use super::{CallId, Cause, FunctionId, Graph, Link, Mark, Marks};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub call: CallId,
    pub function: FunctionId,
    pub choices: usize,
}

pub fn path(graph: &Graph, marks: &Marks, function: FunctionId) -> Vec<Step> {
    let red = Link {
        function,
        mark: Mark::Red,
    };
    steps_of(graph, marks, marks.cause(red))
}

pub fn path_of_call(graph: &Graph, marks: &Marks, call: CallId) -> Vec<Step> {
    let brought = all(graph, marks, call).into_iter();
    let red = brought.filter(|(mark, _)| *mark == Mark::Red);
    let causes = red.map(|(_, cause)| cause);
    let nearest = causes.min_by_key(|cause| marks.steps_through(*cause));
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

#[derive(Clone, Copy)]
struct Given {
    function: FunctionId,
    choices: usize,
}

struct Path<'g> {
    graph: &'g Graph,
    marks: &'g Marks,
    steps: Vec<Step>,
}

impl Path<'_> {
    fn follow(&mut self, cause: Option<Cause>, end: Option<Given>) {
        match cause {
            None | Some(Cause::Infected) => {}
            Some(Cause::Here(call)) => {
                self.steps.extend(end.map(|end| Step {
                    call,
                    function: end.function,
                    choices: end.choices,
                }));
            }
            Some(Cause::Called(call, called)) => {
                self.enter(call, called);
                self.follow(self.marks.cause(called), end);
            }
            Some(Cause::Given {
                call,
                called,
                given,
            }) => {
                self.enter(call, called);
                let last = self.given(call, called, given);
                self.follow(self.marks.cause(called), Some(last));
                self.follow(self.marks.cause(given), end);
            }
        }
    }

    fn enter(&mut self, call: CallId, called: Link) {
        let choices = self.graph.call(call).target.functions.len();
        self.steps.push(Step {
            call,
            function: called.function,
            choices,
        });
    }

    fn given(&self, call: CallId, called: Link, given: Link) -> Given {
        let choices = match called.mark {
            Mark::Calls(parameter) => self.graph.call(call).argument(parameter.position),
            Mark::Red | Mark::NotKnown => None,
        }
        .map_or(0, |value| value.functions.len());
        Given {
            function: given.function,
            choices,
        }
    }
}
