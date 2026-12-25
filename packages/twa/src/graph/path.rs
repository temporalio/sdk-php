use super::{CallId, Cause, FunctionId, Graph, Link, Mark, Marks};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub call: CallId,
    pub function: FunctionId,
    pub choices: usize,
}

pub fn path(graph: &Graph, marks: &Marks, function: FunctionId) -> Vec<Step> {
    let mut path = Path {
        graph,
        marks,
        steps: vec![],
    };
    path.follow(
        Link {
            function,
            mark: Mark::Red,
        },
        None,
    );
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
    fn follow(&mut self, link: Link, end: Option<Given>) {
        match self.marks.cause(link.function, link.mark) {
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
                self.follow(called, end);
            }
            Some(Cause::Given {
                call,
                called,
                given,
            }) => {
                self.enter(call, called);
                self.follow(called, Some(self.given(call, called, given)));
                self.follow(given, end);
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
            Mark::Red | Mark::Grey => None,
        }
        .map_or(0, |value| value.functions.len());
        Given {
            function: given.function,
            choices,
        }
    }
}
