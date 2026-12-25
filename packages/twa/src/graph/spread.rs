use super::{Call, CallId, Cause, FunctionId, Graph, Link, Mark, Marks, ParameterId};
use std::collections::VecDeque;

pub fn spread(graph: &Graph, infected: &[FunctionId]) -> Marks {
    let mut spread = Spread {
        graph,
        marks: Marks::new(graph.functions().len()),
        queue: VecDeque::new(),
    };
    for function in infected {
        spread.add(*function, Mark::Red, Cause::Infected);
    }
    for row in 0..graph.calls().len() {
        spread.start(CallId::new(row));
    }
    while let Some(function) = spread.queue.pop_front() {
        for call in graph.callers_of(function) {
            spread.follow(*call);
        }
    }
    spread.marks
}

struct Spread<'g> {
    graph: &'g Graph,
    marks: Marks,
    queue: VecDeque<FunctionId>,
}

impl Spread<'_> {
    fn add(&mut self, function: FunctionId, mark: Mark, cause: Cause) {
        let mark = match mark {
            Mark::Calls(parameter) if !self.graph.is_inside(function, parameter.function) => {
                Mark::Grey
            }
            mark => mark,
        };
        if self.marks.add(function, mark, cause) {
            self.queue.push_back(function);
        }
    }

    fn start(&mut self, id: CallId) {
        let call = self.graph.call(id);
        for parameter in &call.target.parameters {
            self.add(call.caller, Mark::Calls(*parameter), Cause::Here(id));
        }
        if call.target.unknown.is_some() {
            self.add(call.caller, Mark::Grey, Cause::Here(id));
        }
    }

    fn follow(&mut self, id: CallId) {
        let call = self.graph.call(id);
        for function in &call.target.functions {
            for called in self.links(*function) {
                match called.mark {
                    Mark::Calls(parameter) if parameter.function == *function => {
                        self.give(id, call, called, parameter);
                    }
                    mark => self.add(call.caller, mark, Cause::Called(id, called)),
                }
            }
        }
    }

    fn give(&mut self, id: CallId, call: &Call, called: Link, parameter: ParameterId) {
        let Some(value) = call.argument(parameter.position) else {
            return;
        };
        for parameter in &value.parameters {
            self.add(
                call.caller,
                Mark::Calls(*parameter),
                Cause::Called(id, called),
            );
        }
        if value.unknown.is_some() {
            self.add(call.caller, Mark::Grey, Cause::Called(id, called));
        }
        for function in &value.functions {
            for given in self.links(*function) {
                let mark = match given.mark {
                    Mark::Calls(parameter) if parameter.function == *function => Mark::Grey,
                    mark => mark,
                };
                self.add(
                    call.caller,
                    mark,
                    Cause::Given {
                        call: id,
                        called,
                        given,
                    },
                );
            }
        }
    }

    fn links(&self, function: FunctionId) -> Vec<Link> {
        self.marks
            .of(function)
            .map(|mark| Link { function, mark })
            .collect()
    }
}
