use super::{Call, CallId, Cause, FunctionId, Graph, Link, Mark, Marks, ParameterId};
use std::collections::BTreeMap;

pub fn walk(
    graph: &Graph,
    infected: &[FunctionId],
    is_permitted: impl Fn(CallId, Mark) -> bool,
) -> Marks {
    let mut walk = Walk {
        graph,
        is_permitted,
        marks: Marks::new(graph.functions().len()),
        found: BTreeMap::new(),
    };
    let red = infected.iter().map(|function| Link {
        function: *function,
        mark: Mark::Red,
    });
    let red = red.map(|link| (link, Cause::Infected)).collect();
    walk.found.insert(0, red);
    for row in 0..graph.calls().len() {
        walk.start(CallId::new(row));
    }
    while let Some((steps, found)) = walk.found.pop_first() {
        for (link, cause) in found {
            if !walk.marks.has(link) {
                walk.marks.add(link, cause, steps);
                walk.follow(link);
            }
        }
    }
    walk.marks
}

struct Walk<'g, P> {
    graph: &'g Graph,
    is_permitted: P,
    marks: Marks,
    found: BTreeMap<u32, Vec<(Link, Cause)>>,
}

impl<P: Fn(CallId, Mark) -> bool> Walk<'_, P> {
    fn start(&mut self, id: CallId) {
        let target = &self.graph.call(id).target;
        for parameter in &target.parameters {
            self.find(id, Mark::Calls(*parameter), Cause::Here(id));
        }
        if target.unknown.is_some() {
            self.find(id, Mark::NotKnown, Cause::Here(id));
        }
    }

    fn follow(&mut self, link: Link) {
        let graph = self.graph;
        for id in graph.callers_of(link.function) {
            let call = graph.call(*id);
            if call.target.functions.contains(&link.function) {
                self.enter(*id, call, link);
            }
            if call.gives(link.function) {
                self.give(*id, call, link);
            }
        }
    }

    fn enter(&mut self, id: CallId, call: &Call, called: Link) {
        let Some(parameter) = own_parameter(called) else {
            return self.find(id, called.mark, Cause::Called(id, called));
        };
        let Some(value) = call.argument(parameter.position) else {
            return;
        };
        for parameter in &value.parameters {
            self.find(id, Mark::Calls(*parameter), Cause::Called(id, called));
        }
        if value.unknown.is_some() {
            self.find(id, Mark::NotKnown, Cause::Called(id, called));
        }
        for function in &value.functions {
            for given in self.links(*function) {
                self.find_given(id, called, given);
            }
        }
    }

    fn give(&mut self, id: CallId, call: &Call, given: Link) {
        for function in &call.target.functions {
            for called in self.links(*function) {
                let value =
                    own_parameter(called).and_then(|parameter| call.argument(parameter.position));
                if value.is_some_and(|value| value.functions.contains(&given.function)) {
                    self.find_given(id, called, given);
                }
            }
        }
    }

    fn find_given(&mut self, id: CallId, called: Link, given: Link) {
        let mark = match own_parameter(given) {
            Some(_) => Mark::NotKnown,
            None => given.mark,
        };
        let cause = Cause::Given {
            call: id,
            called,
            given,
        };
        self.find(id, mark, cause);
    }

    fn find(&mut self, id: CallId, mark: Mark, cause: Cause) {
        let function = self.graph.call(id).caller;
        let mark = match mark {
            Mark::Calls(parameter) if !self.graph.is_inside(function, parameter.function) => {
                Mark::NotKnown
            }
            mark => mark,
        };
        let link = Link { function, mark };
        if !self.marks.has(link) && (self.is_permitted)(id, mark) {
            let steps = self.steps(cause);
            self.found.entry(steps).or_default().push((link, cause));
        }
    }

    fn steps(&self, cause: Cause) -> u32 {
        match cause {
            Cause::Infected => 0,
            Cause::Here(_) => 1,
            Cause::Called(_, called) => 1 + self.marks.steps(called),
            Cause::Given { called, given, .. } => {
                1 + self.marks.steps(called) + self.marks.steps(given)
            }
        }
    }

    fn links(&self, function: FunctionId) -> Vec<Link> {
        self.marks.of(function).collect()
    }
}

fn own_parameter(link: Link) -> Option<ParameterId> {
    match link.mark {
        Mark::Calls(parameter) if parameter.function == link.function => Some(parameter),
        _ => None,
    }
}
