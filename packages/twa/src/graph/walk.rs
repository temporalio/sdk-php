use super::bring::{Brought, entered, here, own_parameter, seen_from, through};
use super::{Call, CallId, Cause, FunctionId, Graph, Link, Mark, Marks};
use std::collections::BTreeMap;

pub fn walk(
    graph: &Graph,
    infected: &[FunctionId],
    is_permitted: impl Fn(CallId, Mark, Cause) -> bool,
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
        let id = CallId::new(row);
        walk.find(id, here(graph, id));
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

impl<P: Fn(CallId, Mark, Cause) -> bool> Walk<'_, P> {
    fn follow(&mut self, link: Link) {
        let graph = self.graph;
        for id in graph.callers_of(link.function) {
            let call = graph.call(*id);
            if call.target.functions.contains(&link.function) {
                self.find(*id, entered(graph, &self.marks, *id, link));
            }
            if call.gives(link.function) {
                self.find(*id, self.given(*id, call, link));
            }
        }
    }

    fn given(&self, id: CallId, call: &Call, given: Link) -> Vec<Brought> {
        let called = call.target.functions.iter();
        let called = called.flat_map(|function| self.marks.of(*function));
        let is_given = |called: &Link| {
            own_parameter(*called)
                .and_then(|parameter| call.argument(parameter.position))
                .is_some_and(|value| value.functions.contains(&given.function))
        };
        called
            .filter(is_given)
            .map(|called| through(id, called, given))
            .collect()
    }

    fn find(&mut self, id: CallId, brought: Vec<Brought>) {
        let function = self.graph.call(id).caller;
        for (mark, cause) in brought {
            let mark = seen_from(self.graph, function, mark);
            let link = Link { function, mark };
            if !self.marks.has(link) && (self.is_permitted)(id, mark, cause) {
                let steps = self.marks.steps_through(cause);
                self.found.entry(steps).or_default().push((link, cause));
            }
        }
    }
}
