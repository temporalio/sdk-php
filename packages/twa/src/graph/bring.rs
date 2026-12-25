use super::{CallId, Cause, FunctionId, Graph, Link, Mark, Marks, ParameterId};

pub type Brought = (Mark, Cause);

pub fn all(graph: &Graph, marks: &Marks, id: CallId) -> Vec<Brought> {
    let mut brought = here(graph, id);
    for function in &graph.call(id).target.functions {
        for called in marks.of(*function) {
            brought.extend(entered(graph, marks, id, called));
        }
    }
    let caller = graph.call(id).caller;
    for (mark, _) in &mut brought {
        *mark = seen_from(graph, caller, *mark);
    }
    brought
}

pub fn here(graph: &Graph, id: CallId) -> Vec<Brought> {
    let target = &graph.call(id).target;
    let parameters = target.parameters.iter();
    let mut brought: Vec<_> = parameters
        .map(|parameter| (Mark::Calls(*parameter), Cause::Here(id)))
        .collect();
    brought.extend(target.unknown.map(|_| (Mark::NotKnown, Cause::Here(id))));
    brought
}

pub fn entered(graph: &Graph, marks: &Marks, id: CallId, called: Link) -> Vec<Brought> {
    let cause = Cause::Called(id, called);
    let Some(parameter) = own_parameter(called) else {
        return vec![(called.mark, cause)];
    };
    let Some(value) = graph.call(id).argument(parameter.position) else {
        return vec![];
    };
    let parameters = value.parameters.iter();
    let mut brought: Vec<_> = parameters
        .map(|parameter| (Mark::Calls(*parameter), cause))
        .collect();
    brought.extend(value.unknown.map(|_| (Mark::NotKnown, cause)));
    let given = value.functions.iter().flat_map(|given| marks.of(*given));
    brought.extend(given.map(|given| through(id, called, given)));
    brought
}

pub fn through(call: CallId, called: Link, given: Link) -> Brought {
    let mark = match own_parameter(given) {
        Some(_) => Mark::NotKnown,
        None => given.mark,
    };
    let cause = Cause::Given {
        call,
        called,
        given,
    };
    (mark, cause)
}

pub fn seen_from(graph: &Graph, caller: FunctionId, mark: Mark) -> Mark {
    match mark {
        Mark::Calls(parameter) if !graph.is_inside(caller, parameter.function) => Mark::NotKnown,
        mark => mark,
    }
}

pub fn own_parameter(link: Link) -> Option<ParameterId> {
    match link.mark {
        Mark::Calls(parameter) if parameter.function == link.function => Some(parameter),
        _ => None,
    }
}
